//! Only Mugi's own entries. The session writer and its undo snapshots never see passwords.
use anyhow::{Result, ensure};
use rusqlite::{Connection, params};
use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::Cryptography::*,
    },
    core::w,
};
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone, PartialEq, Eq)]
pub struct Account {
    pub origin: String,
    pub user: String,
}
impl Account {
    pub fn origin(site: &str) -> Option<String> {
        let site = site.trim();
        if site.is_empty() || site.chars().any(char::is_whitespace) {
            return None;
        }
        let url = if site.contains("://") {
            url::Url::parse(site)
        } else {
            url::Url::parse(&format!("https://{site}"))
        }
        .ok()?;
        if !matches!(url.scheme(), "http" | "https")
            || !url.username().is_empty()
            || url.password().is_some()
            || !url.has_host()
        {
            return None;
        }
        Some(url.origin().ascii_serialization())
    }
    pub fn new(site: &str, user: &str) -> Option<Self> {
        let user = user.trim();
        if user.is_empty() || user.chars().any(char::is_control) {
            return None;
        }
        Some(Self {
            origin: Self::origin(site)?,
            user: user.to_owned(),
        })
    }
}

pub struct Vault {
    db: Connection,
    space: String,
}
impl Vault {
    pub fn open(space: &str) -> Result<Self> {
        let dir = crate::storage::space_dir(&crate::storage::root()?, space)?;
        std::fs::create_dir_all(&dir)?;
        Self::init(Connection::open(dir.join("passwords.sqlite3"))?, space)
    }
    fn init(db: Connection, space: &str) -> Result<Self> {
        db.execute_batch("PRAGMA secure_delete=ON; CREATE TABLE IF NOT EXISTS entries(
            origin TEXT NOT NULL, user TEXT NOT NULL, sealed BLOB NOT NULL, PRIMARY KEY(origin,user)) WITHOUT ROWID;")?;
        Ok(Self {
            db,
            space: space.to_owned(),
        })
    }
    pub fn accounts(&self) -> Result<Vec<Account>> {
        let mut q = self
            .db
            .prepare("SELECT origin,user FROM entries ORDER BY origin,user COLLATE NOCASE")?;
        Ok(q.query_map([], |r| {
            Ok(Account {
                origin: r.get(0)?,
                user: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
    }
    pub fn save(
        &self,
        previous: Option<&Account>,
        account: &Account,
        password: &str,
    ) -> Result<()> {
        ensure!(!password.is_empty() && !password.contains('\0'));
        let sealed = self.dpapi(account, password.as_bytes(), true)?;
        if let Some(old) = previous {
            ensure!(
                self.db.execute(
                    "UPDATE entries SET origin=?,user=?,sealed=? WHERE origin=? AND user=?",
                    params![account.origin, account.user, &*sealed, old.origin, old.user]
                )? == 1
            );
        } else {
            self.db.execute(
                "INSERT INTO entries VALUES(?,?,?)",
                params![account.origin, account.user, &*sealed],
            )?;
        }
        Ok(())
    }
    pub fn remove(&self, account: &Account) -> Result<()> {
        ensure!(
            self.db.execute(
                "DELETE FROM entries WHERE origin=? AND user=?",
                params![account.origin, account.user]
            )? == 1
        );
        Ok(())
    }
    pub fn read(&self, account: &Account) -> Result<Zeroizing<Vec<u8>>> {
        let sealed: Vec<u8> = self.db.query_row(
            "SELECT sealed FROM entries WHERE origin=? AND user=?",
            params![account.origin, account.user],
            |r| r.get(0),
        )?;
        self.dpapi(account, &sealed, false)
    }
    fn dpapi(&self, account: &Account, data: &[u8], seal: bool) -> Result<Zeroizing<Vec<u8>>> {
        fn blob(data: &[u8]) -> Result<CRYPT_INTEGER_BLOB> {
            Ok(CRYPT_INTEGER_BLOB {
                cbData: data.len().try_into()?,
                pbData: data.as_ptr().cast_mut(),
            })
        }
        // Bind the ciphertext to this exact account even if two databases are mixed up.
        let context = serde_json::to_vec(&("Mugi/1", &self.space, &account.origin, &account.user))?;
        let (input, entropy) = (blob(data)?, blob(&context)?);
        let mut out = CRYPT_INTEGER_BLOB::default();
        unsafe {
            if seal {
                CryptProtectData(
                    &input,
                    w!("Mugi"),
                    Some(&entropy),
                    None,
                    None,
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut out,
                )?;
            } else {
                CryptUnprotectData(
                    &input,
                    None,
                    Some(&entropy),
                    None,
                    None,
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut out,
                )?;
            }
            ensure!(!out.pbData.is_null());
            let raw = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
            let result = Zeroizing::new(raw.to_vec());
            raw.zeroize();
            let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
            Ok(result)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalize_origins() {
        assert_eq!(
            Account::new("EXAMPLE.com:8443/a?q=1", "test")
                .unwrap()
                .origin,
            "https://example.com:8443"
        );
        for bad in [
            "file:///C:/data",
            "data:text/plain,x",
            "https://user:pw@example.com",
            "https://",
            "",
        ] {
            assert!(Account::new(bad, "test").is_none());
        }
    }
    #[test]
    fn local_vault_round_trip() -> Result<()> {
        let v = Vault::init(Connection::open_in_memory()?, "space-1")?;
        let other = Vault::init(Connection::open_in_memory()?, "space-2")?;
        let a = Account::new("example.test", "猫").unwrap();
        let b = Account::new("example.test", "second").unwrap();
        let sample = " 🐱 synthetic test value ";
        v.save(None, &a, sample)?;
        assert!(v.save(None, &a, "duplicate").is_err());
        assert_eq!(v.accounts()?.len(), 1);
        assert!(other.accounts()?.is_empty());
        let raw: Vec<u8> =
            v.db.query_row("SELECT sealed FROM entries", [], |r| r.get(0))?;
        assert!(!raw.windows(sample.len()).any(|w| w == sample.as_bytes()));
        assert!(other.dpapi(&a, &raw, false).is_err());
        assert!(v.dpapi(&b, &raw, false).is_err());
        assert!(v.read(&a)?.as_slice() == sample.as_bytes());
        v.save(Some(&a), &b, "updated")?;
        assert!(v.read(&a).is_err());
        assert!(v.read(&b)?.as_slice() == b"updated");
        v.remove(&b)?;
        assert!(v.accounts()?.is_empty());
        Ok(())
    }
}
