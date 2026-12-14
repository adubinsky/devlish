// Explicit first launch from an operator-authenticated distribution. No
// credential, signer or admission state is ever imported from the bundle.
use super::*;

pub(super) struct Operator {
    trust: Vec<u8>,
    pub requirements: Vec<u8>,
}

impl Operator {
    pub fn load(path: &Path) -> Result<Self> {
        let dir = open_dir(path)?;
        Ok(Self {
            trust: bytes(&dir, "trust.json", MAX_METADATA_BYTES)?,
            requirements: bytes(&dir, "requirements.json", MAX_METADATA_BYTES)?,
        })
    }

    pub fn initialize(&self, root: &Path, bundle: &Path) -> Result<()> {
        let parent = root.parent().ok_or("missing deployment parent")?;
        let staging = parent.join(format!(".provision-{}-{}", std::process::id(), now()?));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&staging)
            .map_err(msg)?;
        let result = (|| {
            save(&staging.join("trust.json"), &self.trust, 0o600)?;
            save(
                &staging.join("requirements.json"),
                &self.requirements,
                0o600,
            )?;
            // Validate before publishing even the initial trust files.
            let probe = staging.join("probe");
            mkdir(&probe)?;
            mkdir(&probe.join("artifacts"))?;
            inspect(bundle, &staging, Some(&probe), None)?;
            fs::remove_dir_all(probe).map_err(msg)?;
            devlish_audit::admission::initialize(
                &staging.join("admission.json"),
                &self.requirements,
            )?;
            let credentials = staging.join("credentials");
            mkdir(&credentials)?;
            let mut secret = [0u8; 32];
            File::open("/dev/urandom")
                .and_then(|mut f| f.read_exact(&mut secret))
                .map_err(msg)?;
            save(
                &credentials.join("DEVLISH_SERVE_TOKEN"),
                devlish_audit::hex(&secret).as_bytes(),
                0o600,
            )?;
            sync_dir(&credentials)?;
            sync_dir(&staging)?;
            fs::rename(&staging, root).map_err(msg)?;
            sync_dir(parent)
        })();
        if result.is_err() && staging.exists() {
            fs::remove_dir_all(staging).map_err(msg)?;
        }
        result
    }

    // Updates can advance an approved commit and renewal window. Changing
    // publisher, scope or mandatory controls requires separate operator action.
    pub fn check(&self, root: &Path) -> Result<bool> {
        let old = Self::load(root)?;
        if old.trust != self.trust {
            return Err("Publisher trust changed. Review the new authority separately.".into());
        }
        private(&root.join("credentials"))?;
        let credentials = open_dir(&root.join("credentials"))?;
        let token = bytes(&credentials, "DEVLISH_SERVE_TOKEN", 66)?;
        let token = std::str::from_utf8(&token).map_err(msg)?.trim();
        if token.len() != 64
            || !token.bytes().all(|b| b.is_ascii_hexdigit())
            || child(&credentials, "DEVLISH_SERVE_TOKEN", 0)?
                .metadata()
                .map_err(msg)?
                .mode()
                & 0o077
                != 0
        {
            return Err("Repair the existing private service credential.".into());
        }
        if self.requirements == old.requirements {
            return Ok(false);
        }
        let before: Requirements = serde_json::from_slice(&old.requirements).map_err(msg)?;
        let after: Requirements = serde_json::from_slice(&self.requirements).map_err(msg)?;
        let fixed = |raw: &[u8]| -> Result<Value> {
            let mut value: Value = serde_json::from_slice(raw).map_err(msg)?;
            let fields = value.as_object_mut().ok_or("invalid requirements")?;
            for field in [
                "commit",
                "evaluated_at",
                "minimum_sequence",
                "revocations_valid_from",
                "revocations_valid_until",
                "revoked_manifest_sha256",
            ] {
                fields.remove(field);
            }
            Ok(value)
        };
        if fixed(&old.requirements)? != fixed(&self.requirements)?
            || after.minimum_sequence <= before.minimum_sequence
            || after.revocations_valid_from < before.revocations_valid_from
            || before
                .revoked_manifest_sha256
                .iter()
                .any(|d| !after.revoked_manifest_sha256.contains(d))
        {
            return Err(
                "Update requires a newer sequence, retained revocations and unchanged authority."
                    .into(),
            );
        }
        Ok(true)
    }
}
