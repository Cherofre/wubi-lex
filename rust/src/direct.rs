//! Imported macro text is data only. Never pass it to a shell.
pub fn is_macro(word: &str) -> bool {
    word.trim_start()
        .get(..6)
        .is_some_and(|s| s.eq_ignore_ascii_case("$ddcmd"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Notepad,
    Calculator,
}
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Notepad => "记事本",
            Self::Calculator => "计算器",
        }
    }
    pub fn source(self) -> &'static str {
        match self {
            Self::Notepad => "$ddcmd(run(notepad.exe),[记事本])",
            Self::Calculator => "$ddcmd(run(calc.exe),[计算器])",
        }
    }
    pub fn parse(word: &str) -> Option<Self> {
        [Self::Notepad, Self::Calculator]
            .into_iter()
            .find(|a| a.source() == word)
    }
    #[cfg(windows)]
    pub fn launch(self) -> std::io::Result<()> {
        let name = match self {
            Self::Notepad => "notepad.exe",
            Self::Calculator => "calc.exe",
        };
        let mut path = [0u16; 32768];
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetSystemDirectoryW(buf: *mut u16, size: u32) -> u32;
        }
        // SAFETY: the output buffer is writable for the supplied length.
        let size = unsafe { GetSystemDirectoryW(path.as_mut_ptr(), path.len() as u32) } as usize;
        if size == 0 || size >= path.len() {
            return Err(std::io::Error::last_os_error());
        }
        let dir = std::path::PathBuf::from(
            String::from_utf16(&path[..size]).map_err(std::io::Error::other)?,
        );
        std::process::Command::new(dir.join(name))
            .spawn()
            .map(|_| ())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_two_known_actions() {
        for a in [Action::Notepad, Action::Calculator] {
            assert_eq!(Action::parse(a.source()), Some(a));
        }
        for w in [
            " $DDCMD(run(bad))",
            "$ddcmd(run(calc.exe /arg),[计算器])",
            "$ddcmd(run(calc.exe),[计算器]) extra",
        ] {
            assert!(is_macro(w));
            assert!(Action::parse(w).is_none());
        }
    }
}
