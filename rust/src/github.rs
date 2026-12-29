//! Explicit, per-workspace GitHub sync. No checkout and no application-managed tokens.
use crate::{
    irime,
    model::Project,
    personal,
    storage::{Store, hash},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
};
const CONFIG: &str = "exports/sync/github-binding.json";
const FILES: [&str; 4] = [
    "schemes/小鹤音形.json",
    "personal/个人改动.json",
    "irime/flypy_top.txt",
    "irime/flypy_user.txt",
];

#[derive(Default, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Binding {
    pub repo: String,
    pub id: u64,
    pub base: String,
    pub fingerprint: String,
}
pub fn binding(s: &Store) -> Result<Binding> {
    let path = s.resolve(CONFIG)?;
    if !path.try_exists()? {
        return Ok(Binding::default());
    }
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
fn remember(s: &mut Store, b: &Binding) -> Result<()> {
    if binding(s)? != *b {
        s.export(CONFIG, &serde_json::to_vec_pretty(b)?)?;
    }
    Ok(())
}
fn repo_name(name: &str) -> bool {
    let parts: Vec<_> = name.split('/').collect();
    parts.len() == 2
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.len() <= 100
                && !p.starts_with(['.', '-'])
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
        })
}
fn command(bin: &str) -> Command {
    let mut c = Command::new(bin);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    c.env("GH_PROMPT_DISABLED", "1")
        .env("GH_HOST", "github.com");
    c
}
fn identity(name: &str) -> Result<u64> {
    ensure!(repo_name(name), "请输入 GitHub 用户名/仓库名");
    let out = command("gh")
        .args(["api", "--hostname", "github.com", &format!("repos/{name}")])
        .output()
        .context("请安装 GitHub CLI（gh）")?;
    ensure!(
        out.status.success(),
        "无法访问仓库，请检查网络、仓库名和 gh auth login 登录状态"
    );
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    verify_identity(name, &meta)
}
fn verify_identity(name: &str, meta: &serde_json::Value) -> Result<u64> {
    ensure!(
        meta["private"] == true
            && meta["visibility"] == "private"
            && meta["full_name"]
                .as_str()
                .is_some_and(|v| v.eq_ignore_ascii_case(name)),
        "只允许绑定 GitHub 私有仓库，拒绝公开仓库或重定向"
    );
    meta["id"].as_u64().context("仓库 ID 缺失")
}

// Git only sees our temporary bare repository. Never run hooks, URL rewrites or
// filters from a local checkout. Payloads go through stdin, never arguments.
struct Remote {
    dir: tempfile::TempDir,
    url: String,
}
impl Remote {
    fn git(&self, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>> {
        let mut cmd = command("git");
        for (k, _) in std::env::vars_os() {
            if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
                cmd.env_remove(k);
            }
        }
        let mut child = cmd
            .current_dir(self.dir.path())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env(
                "GIT_CONFIG_GLOBAL",
                if cfg!(windows) { "NUL" } else { "/dev/null" },
            )
            .env(
                "GIT_ALLOW_PROTOCOL",
                if cfg!(test) { "file:https" } else { "https" },
            )
            .env("GIT_TERMINAL_PROMPT", "0")
            .args([
                "-c",
                "credential.helper=!gh auth git-credential",
                "-c",
                "http.followRedirects=false",
                "-c",
                "http.lowSpeedLimit=32",
                "-c",
                "http.lowSpeedTime=45",
                "-c",
                "user.name=WubiLex",
                "-c",
                "user.email=wubilex@users.noreply.github.com",
            ])
            .args(args)
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("请安装 Git 并检查 PATH")?;
        let write = input.map(|bytes| child.stdin.take().unwrap().write_all(bytes));
        let out = child.wait_with_output()?;
        ensure!(
            out.status.success(),
            "Git {} 失败，请检查 main、网络及 GitHub 权限后重新比较",
            args[0]
        );
        write.transpose()?;
        Ok(out.stdout)
    }
    fn line(&self, args: &[&str]) -> Result<String> {
        Ok(String::from_utf8(self.git(args, None)?)?.trim().to_owned())
    }
    fn fetch(s: &Store, url: String) -> Result<Self> {
        let me = Self {
            dir: tempfile::Builder::new()
                .prefix(".github-")
                .tempdir_in(&s.root)?,
            url,
        };
        me.line(&["init", "--bare", "--template="])?;
        me.line(&[
            "fetch",
            "--quiet",
            "--no-tags",
            "--depth=20",
            &me.url,
            "refs/heads/main",
        ])?;
        Ok(me)
    }
    fn tip(&self) -> Result<String> {
        self.line(&["rev-parse", "FETCH_HEAD"])
    }
    fn history(&self) -> Result<Vec<(String, String)>> {
        Ok(self
            .line(&[
                "log",
                "-20",
                "--format=%H %cs",
                "FETCH_HEAD",
                "--",
                FILES[0],
            ])?
            .lines()
            .filter_map(|s| s.split_once(' '))
            .map(|(h, d)| (h.into(), d.into()))
            .collect())
    }
    fn project(&self, rev: &str) -> Result<Project> {
        let raw = self.git(&["show", &format!("{}:{}", rev, FILES[0])], None)?;
        let mut p: Project = serde_json::from_slice(&raw).context("云端整套方案格式错误")?;
        ensure!(
            p.version == 1 && !p.tables.is_empty() && p == personal::portable(&p)?,
            "只接受 WubiLex 导出的整套方案"
        );
        personal::validate(&p.personal)?;
        ensure!(
            p.rankings.keys().all(|code| crate::lex::valid_code(code)),
            "云端排序编码无效"
        );
        p.assign_ids();
        Ok(p)
    }
    fn commit(&self, head: &str, project: &Project) -> Result<String> {
        let (_, profile) = personal::encode(&project.personal)?;
        let (_, top, user) = irime::render(project, true)?;
        self.line(&["read-tree", head])?;
        for (path, bytes) in FILES
            .iter()
            .zip([serde_json::to_vec(project)?, profile, top, user])
        {
            let blob =
                String::from_utf8(self.git(&["hash-object", "-w", "--stdin"], Some(&bytes))?)?;
            self.line(&[
                "update-index",
                "--add",
                "--cacheinfo",
                "100644",
                blob.trim(),
                path,
            ])?;
        }
        let tree = self.line(&["write-tree"])?;
        self.line(&[
            "commit-tree",
            &tree,
            "-p",
            head,
            "-m",
            "Update WubiLex scheme and dictionaries",
        ])
    }
    fn publish(&self, rev: &str) -> Result<()> {
        self.line(&[
            "push",
            "--no-follow-tags",
            &self.url,
            &format!("{rev}:refs/heads/main"),
        ])
        .context("未确认上传。若主电脑已更新，请先比较并合并")?;
        ensure!(
            self.line(&["ls-remote", &self.url, "refs/heads/main"])?
                .split_whitespace()
                .next()
                == Some(rev),
            "云端版本已变化，请重新比较"
        );
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Same,
    Local,
    Cloud,
    Both,
    Historical,
}
#[derive(Clone, Debug)]
pub struct Review {
    pub binding: Binding,
    pub tip: String,
    pub selected: String,
    pub local: String,
    pub status: Status,
    pub details: String,
    pub history: Vec<(String, String)>,
}
pub enum Request {
    Compare(String),
    History(Box<Review>, String),
    Pull(Box<Review>, bool),
    Upload(Box<Review>),
    Unbind,
}
pub enum Response {
    Reviewed(Box<Review>),
    Pulled(Option<personal::Plan>),
    Unbound,
}
fn local(s: &Store) -> Result<Project> {
    if s.project.tables.is_empty() {
        return Ok(Project::default());
    }
    s.saved_checksum()?;
    let mut p = personal::portable(&s.project)?;
    p.assign_ids();
    Ok(p)
}
fn fingerprint(p: &Project) -> Result<String> {
    Ok(hash(&serde_json::to_vec(p)?))
}
type Candidates<'a> = BTreeMap<&'a str, Vec<(usize, &'a str, bool, bool, Option<u16>)>>;
fn delta(remote: &Project, local: &Project) -> String {
    fn groups(p: &Project) -> Candidates<'_> {
        let mut all = BTreeMap::<_, Vec<_>>::new();
        for (i, t) in p.tables.iter().enumerate() {
            for e in &t.entries {
                all.entry(e.code.as_str()).or_default().push((
                    i,
                    e.word.as_str(),
                    e.fixed,
                    e.deleted,
                    e.weight,
                ));
            }
        }
        all
    }
    let a = groups(remote);
    let b = groups(local);
    let mut changes = Vec::new();
    for key in a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))) {
        if a.get(key) != b.get(key) {
            changes.push(*key)
        }
    }
    let mut info = format!(
        "云端 {} 表 / {} 条，本机 {} 表 / {} 条。候选差异 {} 组",
        remote.tables.len(),
        a.values().map(Vec::len).sum::<usize>(),
        local.tables.len(),
        b.values().map(Vec::len).sum::<usize>(),
        changes.len()
    );
    if remote.tables != local.tables {
        info.push_str("。分表内容或词序不同")
    }
    if remote.personal != local.personal || remote.rankings != local.rankings {
        info.push_str("。个人记录或排序不同");
        let keys = remote
            .personal
            .keys()
            .chain(local.personal.keys())
            .collect::<std::collections::BTreeSet<_>>();
        let describe = |p: &Project, key: &str| {
            p.personal
                .get(key)
                .map(|r| r.value.describe())
                .unwrap_or_else(|| "无记录".into())
        };
        for key in keys
            .into_iter()
            .filter(|k| remote.personal.get(*k) != local.personal.get(*k))
            .take(40)
        {
            info.push_str(&format!(
                "\n个人改动  {}    {} → {}",
                key.replace('\t', " "),
                describe(remote, key),
                describe(local, key)
            ));
        }
    }
    for code in changes.iter().take(100) {
        let describe = |map: &Candidates<'_>| {
            map.get(*code)
                .map(|rows| {
                    rows.iter()
                        .map(|(i, w, f, d, weight)| {
                            format!(
                                "表{} {}{}{}{}",
                                i + 1,
                                if crate::direct::is_macro(w) {
                                    "[直通宏]"
                                } else {
                                    w
                                },
                                if *f { "#固" } else { "" },
                                if *d { "#删" } else { "" },
                                weight.map(|x| format!("（权重 {x}）")).unwrap_or_default()
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("、")
                })
                .unwrap_or_else(|| "空".into())
        };
        info.push_str(&format!("\n{code}   {} → {}", describe(&a), describe(&b)));
    }
    if changes.len() > 100 {
        info.push_str("\n仅显示前 100 组")
    }
    info
}

fn review(s: &mut Store, remote: &Remote, mut b: Binding, pick: Option<String>) -> Result<Review> {
    let tip = remote.tip()?;
    let selected = pick.unwrap_or_else(|| tip.clone());
    let history = remote.history()?;
    ensure!(
        selected == tip || history.iter().any(|(h, _)| h == &selected),
        "请选择当前仓库最近的历史版本"
    );
    let p = local(s)?;
    let local = fingerprint(&p)?;
    let empty = remote
        .line(&["ls-tree", &selected, "--", FILES[0]])?
        .is_empty();
    if empty {
        ensure!(
            history.is_empty()
                && (b.base.is_empty() || b.base == tip)
                && !p.tables.is_empty()
                && remote
                    .line(&["ls-tree", "--name-only", &tip])?
                    .lines()
                    .all(|f| matches!(f, "README.md" | ".gitignore" | "LICENSE")),
            "main 中缺少整套方案，已停止。新仓库请先创建 README 后用有词库的电脑绑定"
        );
    }
    let cloud = if empty {
        Project::default()
    } else {
        remote.project(&selected)?
    };
    let status = if selected != tip {
        Status::Historical
    } else if p == cloud {
        Status::Same
    } else if empty || (b.base == tip && !p.tables.is_empty()) {
        Status::Local
    } else if p.tables.is_empty() || local == b.fingerprint {
        Status::Cloud
    } else {
        Status::Both
    };
    if status == Status::Same || empty {
        b.base = tip.clone();
        b.fingerprint = fingerprint(&cloud)?;
    }
    let details = delta(&cloud, &p);
    remember(s, &b)?;
    Ok(Review {
        binding: b,
        tip,
        selected,
        local,
        status,
        details,
        history,
    })
}
fn guard(s: &Store, r: &Remote, v: &Review) -> Result<Project> {
    let p = local(s)?;
    ensure!(
        binding(s)? == v.binding && r.tip()? == v.tip && fingerprint(&p)? == v.local,
        "绑定、本机或云端已变化，请重新比较"
    );
    Ok(p)
}
fn pull(s: &mut Store, r: &Remote, v: &Review, merge: bool) -> Result<Option<personal::Plan>> {
    let before = guard(s, r, v)?;
    ensure!(
        matches!(v.status, Status::Both | Status::Cloud | Status::Historical),
        "无法拉取当前版本"
    );
    let next = r.project(&v.selected)?;
    let plan = if merge {
        Some(personal::plan(&next, before.personal.clone())?)
    } else {
        None
    };
    if !before.tables.is_empty() {
        personal::export_scheme(s)?;
    }
    // Restoring an older snapshot is a local change against the current tip.
    let mut b = v.binding.clone();
    b.base = v.tip.clone();
    b.fingerprint = if v.selected == v.tip {
        fingerprint(&next)?
    } else {
        fingerprint(&r.project(&v.tip)?)?
    };
    let prior = fs::read(s.resolve(CONFIG)?)?;
    ensure!(
        serde_json::from_slice::<Binding>(&prior)? == v.binding,
        "仓库绑定已变动"
    );
    s.replace_scheme(next, (CONFIG, serde_json::to_vec_pretty(&b)?, hash(&prior)))?;
    Ok(plan)
}
fn check_cancel(stop: &AtomicBool) -> Result<()> {
    ensure!(!stop.load(Ordering::Relaxed), "已取消");
    Ok(())
}
pub fn run(s: &mut Store, req: Request, stop: &AtomicBool) -> Result<Response> {
    let known = binding(s)?;
    let name = match &req {
        Request::Compare(name) => name.trim().to_owned(),
        Request::Unbind => {
            remember(s, &Binding::default())?;
            return Ok(Response::Unbound);
        }
        _ => known.repo.clone(),
    };
    let id = identity(&name)?;
    let b = if known.id == 0 {
        Binding {
            repo: name.clone(),
            id,
            ..Default::default()
        }
    } else {
        ensure!(
            known.repo.eq_ignore_ascii_case(&name) && known.id == id,
            "仓库身份有变，若要更换请先解除绑定"
        );
        known
    };
    check_cancel(stop)?;
    let r = Remote::fetch(s, format!("https://github.com/{name}.git"))?;
    check_cancel(stop)?;
    let info = match req {
        Request::Compare(_) => review(s, &r, b, None)?,
        Request::History(v, sha) => {
            guard(s, &r, &v)?;
            review(s, &r, b, Some(sha))?
        }
        Request::Pull(v, merge) => return Ok(Response::Pulled(pull(s, &r, &v, merge)?)),
        Request::Upload(v) => {
            let p = guard(s, &r, &v)?;
            ensure!(
                v.status == Status::Local && v.tip == b.base && v.selected == v.tip,
                "未确认同步基线，拒绝覆盖云端"
            );
            personal::export_scheme(s)?;
            let sha = r.commit(&v.tip, &p)?;
            ensure!(
                identity(&name)? == id && binding(s)? == b && fingerprint(&local(s)?)? == v.local,
                "同步信息有变，请重新比较"
            );
            check_cancel(stop)?;
            r.publish(&sha)?;
            let mut b = b;
            b.base = sha.clone();
            b.fingerprint = v.local.clone();
            remember(s, &b).context("已推送，但本机版本记录失败，请重新比较")?;
            let mut history = v.history;
            history.insert(0, (sha.clone(), "本次上传".into()));
            history.truncate(20);
            Review {
                binding: b,
                tip: sha.clone(),
                selected: sha,
                local: v.local,
                status: Status::Same,
                details: "上传完成，已核对 main 提交。".into(),
                history,
            }
        }
        Request::Unbind => unreachable!(),
    };
    Ok(Response::Reviewed(Box::new(info)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restrict_repo_and_visibility() {
        assert!(repo_name("owner/data.repo"));
        for bad in [
            "https://github.com/a/b",
            "-o/x",
            "o/..",
            "o/r?x",
            "a/b/c",
            "a/",
            "owner/@abc",
            "x/y\\z",
        ] {
            assert!(!repo_name(bad))
        }
        let mut meta = serde_json::json!({"full_name":"owner/data","private":true,"visibility":"private","id":42});
        assert_eq!(verify_identity("owner/data", &meta).unwrap(), 42);
        assert!(verify_identity("other/data", &meta).is_err());
        meta["private"] = false.into();
        assert!(verify_identity("owner/data", &meta).is_err());
    }
    #[test]
    fn two_devices_backup_conflict_history_and_stale_push() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut a = Store::open(&tmp.path().join("电脑 A"))?;
        let mut b = Store::open(&tmp.path().join("电脑 B"))?;
        let origin = Remote {
            dir: tempfile::tempdir()?,
            url: String::new(),
        };
        origin.line(&["init", "--bare", "--template="])?;
        let tree = origin.line(&["mktree"])?;
        let base = origin.line(&["commit-tree", &tree, "-m", "init"])?;
        origin.line(&["update-ref", "refs/heads/main", &base])?;
        let fetch = |s: &Store| Remote::fetch(s, origin.dir.path().to_string_lossy().into_owned());
        let source = tmp.path().join("用户.txt");
        fs::write(
            &source,
            "\u{feff}---config@码表分类=主码\n---config@码表别名=用户\n示例\tabcd#固\n停用\tabcd#删\n",
        )?;
        a.import_file(&source)?;
        a.save()?;
        let first = fetch(&a)?;
        let verified = Binding {
            repo: "owner/data".into(),
            id: 42,
            ..Default::default()
        };
        let v = review(&mut a, &first, verified.clone(), None)?;
        assert_eq!(v.status, Status::Local);
        let init = first.commit(&base, &local(&a)?)?;
        first.publish(&init)?;
        let second = fetch(&b)?;
        assert_eq!(
            second
                .line(&["ls-tree", "-r", "--name-only", &init])?
                .lines()
                .count(),
            4
        );
        let v = review(&mut b, &second, verified.clone(), None)?;
        assert_eq!(binding(&b)?, verified);
        assert!(b.resolve(CONFIG)?.is_file());
        assert_eq!(v.status, Status::Cloud);
        pull(&mut b, &second, &v, false)?;
        assert_eq!(local(&a)?, local(&b)?);
        let stored = binding(&b)?;
        let v = review(&mut b, &second, stored, None)?;
        assert_eq!(v.status, Status::Same);
        b.project.tables[0].entries[0].fixed = false;
        b.save()?;
        assert!(guard(&b, &second, &v).is_err());
        let stale = second.commit(&init, &local(&b)?)?;
        a.project.tables[0].entries[0].word = "新版".into();
        a.save()?;
        let latest = second.commit(&init, &local(&a)?)?;
        second.publish(&latest)?;
        assert!(second.publish(&stale).is_err());
        let third = fetch(&b)?;
        let v = review(&mut b, &third, v.binding, None)?;
        assert_eq!(v.status, Status::Both);
        let plan = pull(&mut b, &third, &v, true)?;
        assert!(plan.is_some());
        assert_eq!(local(&a)?, local(&b)?);
        assert!(b.backups()?.iter().any(|n| n.ends_with("project.json")));
        let stored = binding(&b)?;
        let older = review(&mut b, &third, stored, Some(init))?;
        assert_eq!(older.status, Status::Historical);
        pull(&mut b, &third, &older, false)?;
        let b = Store::open(&b.root)?;
        assert!(b.project.tables[0].entries[0].fixed);
        assert!(b.project.tables[0].entries[1].deleted);
        assert_eq!(binding(&b)?.base, latest);
        Ok(())
    }
}
