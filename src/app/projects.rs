use super::*;

enum SaveMode {
    Auto,
    Save,
    SaveAs,
}

impl Editor {
    pub(super) fn choose_project(&mut self, ctx: &Context) {
        if self.busy.is_some() {
            return;
        }
        let mut dialog = rfd::FileDialog::new();
        match project_directory() {
            Ok(dir) => dialog = dialog.set_directory(dir),
            Err(error) => self.set_notice(error.to_string(), true),
        }
        if let Some(path) = dialog
            .set_title(tr("Открыть проект", "Open project"))
            .add_filter(
                tr("Проекты MemeForge", "MemeForge projects"),
                &[PROJECT_EXTENSION, LEGACY_PROJECT_EXTENSION],
            )
            .pick_file()
        {
            self.request(Pending::Project(path), ctx);
        }
    }

    pub(super) fn autosave(&mut self, ctx: &Context) {
        if !self.dirty() {
            self.save_timer = None;
            return;
        }
        let Some(state) = &self.state else { return };
        let revision = state.revision;
        if self.busy.is_some()
            || self.confirm.is_some()
            || self.drag.is_some()
            || self
                .backup
                .as_ref()
                .is_some_and(|(_, rev)| *rev == revision)
        {
            return;
        }
        let timer = self.save_timer.get_or_insert((revision, Instant::now()));
        if timer.0 != revision {
            *timer = (revision, Instant::now());
        }
        let remaining = Duration::from_secs(2).saturating_sub(timer.1.elapsed());
        if !remaining.is_zero() {
            ctx.request_repaint_after(remaining);
            return;
        }
        self.save_timer = None;
        self.write_project(SaveMode::Auto);
    }

    pub(super) fn save_project(&mut self, choose_path: bool) {
        self.write_project(if choose_path {
            SaveMode::SaveAs
        } else {
            SaveMode::Save
        });
    }

    fn write_project(&mut self, mode: SaveMode) {
        if self.busy.is_some() {
            return;
        }
        let Some(state) = &self.state else { return };
        let (path, busy) = match self.save_destination(mode) {
            Ok(Some(destination)) => destination,
            Ok(None) => return,
            Err(error) => {
                self.set_notice(error.to_string(), true);
                return;
            }
        };
        self.send(
            Task::SaveProject {
                path,
                document: state.document.clone(),
                revision: state.revision,
            },
            busy,
        );
    }

    fn save_destination(&self, mode: SaveMode) -> anyhow::Result<Option<(PathBuf, Busy)>> {
        let current = self.project_path.as_deref();
        if matches!(mode, SaveMode::SaveAs) {
            let stem = current
                .and_then(Path::file_stem)
                .and_then(|stem| stem.to_str())
                .map_or_else(|| self.stem(), str::to_owned);
            let path = rfd::FileDialog::new()
                .set_title(tr("Сохранить проект", "Save project"))
                .set_file_name(format!("{stem}.{PROJECT_EXTENSION}"))
                .add_filter(
                    tr("Проект MemeForge", "MemeForge project"),
                    &[PROJECT_EXTENSION],
                )
                .save_file()
                .and_then(|path| extension(path, PROJECT_EXTENSION));
            return Ok(path.map(|p| (p, Busy::Save)));
        }

        let native = current.filter(|p| has_extension(p, PROJECT_EXTENSION));
        if let Some(path) = native
            && matches!(mode, SaveMode::Save)
        {
            return Ok(Some((path.to_owned(), Busy::Save)));
        }
        let dir = project_directory()?;
        if let Some(path) = native {
            if autosave_in_place(path, &dir) {
                return Ok(Some((path.to_owned(), Busy::Save)));
            }
            if let Some((backup, _)) = &self.backup {
                return Ok(Some((backup.clone(), Busy::Backup)));
            }
        }
        let busy = if native.is_some() {
            Busy::Backup
        } else {
            Busy::Save
        };
        Ok(Some((new_project_path(&dir, &self.stem())?, busy)))
    }
}

fn new_project_path(dir: &Path, stem: &str) -> anyhow::Result<PathBuf> {
    let name = stem
        .chars()
        .take(60)
        .collect::<String>()
        .replace(['<', '>', ':', '"', '/', '\\', '|', '?', '*'], "_");
    let file = tempfile::Builder::new()
        .prefix(&format!("{name}-"))
        .suffix(".memeforge")
        .tempfile_in(dir)
        .map_err(|error| {
            anyhow::Error::msg(trf!(
                "Не удалось создать проект: {error}",
                "Could not create project: {error}"
            ))
        })?;
    Ok(file.path().to_owned())
}

fn project_directory() -> anyhow::Result<PathBuf> {
    use anyhow::Context as _;
    let user = directories::UserDirs::new()
        .context(tr("Не найдена домашняя папка", "Home directory not found"))?;
    #[cfg(windows)]
    let documents = user.home_dir().join("Documents");
    #[cfg(not(windows))]
    let documents = user
        .document_dir()
        .map(Path::to_owned)
        .unwrap_or_else(|| user.home_dir().join("Documents"));
    ensure_project_directory(&documents)
}

fn ensure_project_directory(documents: &Path) -> anyhow::Result<PathBuf> {
    let dir = documents.join("MemeForge");
    std::fs::create_dir_all(&dir).map_err(|error| {
        anyhow::Error::msg(trf!(
            "Не удалось создать {}: {error}",
            "Could not create {}: {error}",
            dir.display()
        ))
    })?;
    Ok(dir)
}

#[test]
fn project_folder_is_created_and_reused() {
    let root = tempfile::tempdir().unwrap();
    let docs = root.path().join("Documents");
    let dir = ensure_project_directory(&docs).unwrap();
    assert_eq!(dir, docs.join("MemeForge"));
    assert!(dir.is_dir());
    assert_eq!(ensure_project_directory(&docs).unwrap(), dir);
}

fn autosave_in_place(path: &Path, folder: &Path) -> bool {
    path.parent() == Some(folder) && has_extension(path, PROJECT_EXTENSION)
}

#[test]
fn autosave_preserves_external_and_legacy_files() {
    let dir = Path::new("Documents/MemeForge");
    assert!(autosave_in_place(&dir.join("тест.memeforge"), dir));
    assert!(!autosave_in_place(&dir.join("old.clime"), dir));
    assert!(!autosave_in_place(Path::new("other/test.memeforge"), dir));
}
