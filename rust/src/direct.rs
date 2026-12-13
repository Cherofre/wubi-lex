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
    pub const ALL: [Self; 2] = [Self::Notepad, Self::Calculator];
    pub fn code(self) -> &'static str {
        match self {
            Self::Notepad => "oju",
            Self::Calculator => "ojs",
        }
    }
    pub fn lookup(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|a| a.code().eq_ignore_ascii_case(code))
    }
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
        Self::ALL.into_iter().find(|a| a.source() == word)
    }
    #[cfg(windows)]
    pub fn launch(self) -> std::io::Result<()> {
        let name = match self {
            Self::Notepad => "notepad.exe",
            Self::Calculator => "calc.exe",
        };
        let mut path = [0u16; 32768];
        use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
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
/// Only the focused command window feeds this buffer. Stop accepting letters
/// after an invalid key, so "oju..." can never launch by truncation.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Input {
    bytes: [u8; 3],
    len: usize,
    invalid: bool,
}
impl Input {
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    pub fn letter(&mut self, key: u8) {
        if self.invalid || !key.is_ascii_alphabetic() || self.len == self.bytes.len() {
            self.invalid = true;
            return;
        }
        self.bytes[self.len] = key.to_ascii_lowercase();
        self.len += 1;
    }
    pub fn backspace(&mut self) {
        if self.invalid {
            self.clear();
        } else if self.len > 0 {
            self.len -= 1;
            self.bytes[self.len] = 0;
        }
    }
    pub fn text(&self) -> &str {
        if self.invalid {
            return "输入无效，请退格重输";
        }
        std::str::from_utf8(&self.bytes[..self.len]).unwrap_or_default()
    }
    pub fn candidate(&self) -> Option<Action> {
        Action::lookup(self.text())
    }
    pub fn confirm(&mut self) -> Option<Action> {
        let result = self.candidate();
        self.clear();
        result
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

#[cfg(test)]
mod command_tests {
    use super::*;
    #[test]
    fn commands_are_explicit_exact_and_single_use() {
        for action in Action::ALL {
            let mut input = Input::default();
            assert_eq!(Action::lookup(action.code()), Some(action));
            for ch in action.code().bytes() {
                input.letter(ch.to_ascii_uppercase());
            }
            assert_eq!(input.candidate(), Some(action));
            assert_eq!(input.confirm(), Some(action));
            assert_eq!(input.confirm(), None);
            assert_eq!(input, Input::default());
        }
    }
    #[test]
    fn partial_unknown_or_excess_keys_cannot_launch() {
        for s in [
            "",
            "o",
            "oj",
            "oJt",
            "ojux",
            "ojs!",
            "calc.exe",
            "oju ",
            "ojszzzzzz",
        ] {
            let mut input = Input::default();
            for b in s.bytes() {
                input.letter(b);
            }
            assert_eq!(input.confirm(), None, "{s}");
        }
        let mut input = Input::default();
        for b in b"ojx" {
            input.letter(*b);
        }
        input.backspace();
        input.letter(b's');
        assert_eq!(input.candidate(), Some(Action::Calculator));
        input.clear();
        assert_eq!(input.confirm(), None);
    }
}
