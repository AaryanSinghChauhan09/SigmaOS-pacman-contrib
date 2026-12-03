//! SigmaOS-pacman-contrib — pacman helper utilities CLI.
//!
//! Subcommands mirror upstream pacman-contrib tools, backed by the
//! library modules in this crate:
//!
//!   sigmaos-pacman-contrib search <db-dir> <query>
//!   sigmaos-pacman-contrib expac <db-dir> <pattern> <format>
//!   sigmaos-pacman-contrib tree <db-dir> <pkg> [depth]
//!   sigmaos-pacman-contrib checkupdates <localdb> <syncdb-dir>...
//!   sigmaos-pacman-contrib pacdiff <dir>
//!   sigmaos-pacman-contrib updpkgsums <file>...
//!   sigmaos-pacman-contrib cache <pkg-cache-dir>
//!   sigmaos-pacman-contrib namcap <pkginfo> [files-list]
//!   sigmaos-pacman-contrib checkpkg <pkginfo> <files.list>
//!
//! `files.list` for namcap: one path per line; prefix `backup ` to mark
//! a declared backup file. For checkpkg: `<octal-mode> <path>` per line.

use pacman_contrib as pc;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn usage() -> ! {
    eprintln!("usage: sigmaos-pacman-contrib <search|expac|tree|checkupdates|pacdiff|rankmirrors|updpkgsums|cache|namcap|checkpkg|vercmp|siglevel|verify|orphans|missingdeps|mirrorlist> [args]");
    std::process::exit(2);
}

fn need(args: &[String], n: usize) -> bool {
    args.len() >= n
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    match run(&args[0], &args[1..]) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("sigmaos-pacman-contrib: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(cmd: &str, rest: &[String]) -> Result<(), String> {
    match cmd {
        "search" => {
            if !need(rest, 2) {
                usage();
            }
            let db = pc::load_db_dir(Path::new(&rest[0])).map_err(|e| e.to_string())?;
            for hit in pc::search_packages(&db, &rest[1]) {
                println!("{}", pc::format_hit(&hit, "db"));
            }
            Ok(())
        }
        "expac" => {
            if !need(rest, 3) {
                usage();
            }
            let db = pc::load_db_dir(Path::new(&rest[0])).map_err(|e| e.to_string())?;
            for line in pc::expac_run(&db, &rest[1], &rest[2]) {
                println!("{line}");
            }
            Ok(())
        }
        "tree" => {
            if !need(rest, 2) {
                usage();
            }
            let depth = rest.get(2).and_then(|s| s.parse().ok()).unwrap_or(3);
            let db = pc::load_db_dir(Path::new(&rest[0])).map_err(|e| e.to_string())?;
            let node = pc::dep_tree(&db, &rest[1], depth).map_err(|e| e.to_string())?;
            print!("{}", pc::render_tree(&node));
            Ok(())
        }
        "checkupdates" => {
            if !need(rest, 2) {
                usage();
            }
            let local = pc::load_localdb(Path::new(&rest[0])).map_err(|e| e.to_string())?;
            let mut sync = std::collections::BTreeMap::new();
            for dir in &rest[1..] {
                let name = Path::new(dir)
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| dir.clone());
                let db = pc::load_db_dir(Path::new(dir)).map_err(|e| e.to_string())?;
                sync.insert(name, db);
            }
            let ups = pc::check_updates(&local, &sync);
            print!("{}", pc::render_updates(&ups));
            Ok(())
        }
        "pacdiff" => {
            if !need(rest, 1) {
                usage();
            }
            let files =
                pc::pacdiff::find_pac_files(Path::new(&rest[0])).map_err(|e| e.to_string())?;
            let s = pc::pacdiff_summary(&files);
            for f in &files {
                println!(
                    "{} {} -> {}",
                    f.kind.suffix(),
                    f.path.display(),
                    f.target.display()
                );
            }
            println!(
                "pacnew={} pacsave={} pacorig={}",
                s.pacnew, s.pacsave, s.pacorig
            );
            Ok(())
        }
        "rankmirrors" => {
            if !need(rest, 1) {
                usage();
            }
            let text = std::fs::read_to_string(&rest[0]).map_err(|e| e.to_string())?;
            let mirrors = pc::parse_mirrorlist(&text);
            let ranked = pc::rank_by_probing(&mirrors);
            print!("{}", pc::render_ranked(&ranked));
            Ok(())
        }
        "mirrorlist" => {
            // pacman-mirrorlist: fetch a generated mirrorlist.
            match pc::mirrorlist::parse_args(rest) {
                Ok(opts) => {
                    let text = pc::mirrorlist::fetch(&opts).map_err(|e| e.to_string())?;
                    print!("{text}");
                    Ok(())
                }
                Err(e) if e == "help" => {
                    eprintln!("usage: sigmaos-pacman-contrib mirrorlist [--country CC] [--protocol http|https] [--ipv4|--ipv6]");
                    std::process::exit(0);
                }
                Err(e) => Err(e),
            }
        }
        "updpkgsums" => {
            if rest.is_empty() {
                usage();
            }
            let paths: Vec<PathBuf> = rest.iter().map(PathBuf::from).collect();
            let ds = pc::digest_all(&paths).map_err(|e| e.to_string())?;
            print!("{}", pc::to_sums_file(&ds));
            Ok(())
        }
        "cache" => {
            if !need(rest, 1) {
                usage();
            }
            let files =
                pc::cache::scan_cache_dir(Path::new(&rest[0])).map_err(|e| e.to_string())?;
            // Best-effort installed map: pkgname -> expected cache filename.
            let mut installed = std::collections::BTreeMap::new();
            if let Ok(localdb) = std::env::var("SIGMAOS_LOCALDB") {
                if let Ok(pkgs) = pc::load_localdb(Path::new(&localdb)) {
                    for (name, p) in pkgs {
                        let ver = p
                            .version
                            .split_once(':')
                            .map(|(_, r)| r)
                            .unwrap_or(&p.version);
                        let arch = if p.arch.is_empty() { "x86_64" } else { &p.arch };
                        let fname = format!("{name}-{ver}-{arch}.pkg.tar.zst");
                        installed.insert(name, fname);
                    }
                }
            }
            let plan = pc::cleanup_plan(&files, &pc::CachePolicy::default(), &installed);
            println!("{}", plan.summary());
            Ok(())
        }
        "namcap" => {
            if !need(rest, 1) {
                usage();
            }
            let text = std::fs::read_to_string(&rest[0]).map_err(|e| e.to_string())?;
            let meta = pc::parse_pkginfo(&text);
            let mut pkg = pc::PackageFiles {
                meta,
                ..Default::default()
            };
            if let Some(list) = rest.get(1) {
                for line in std::fs::read_to_string(list)
                    .map_err(|e| e.to_string())?
                    .lines()
                {
                    let line = line.trim();
                    if let Some(b) = line.strip_prefix("backup ") {
                        pkg.backups.push(b.to_string());
                    } else if !line.is_empty() {
                        pkg.files.push(line.to_string());
                    }
                }
            }
            let findings = pc::namcap_check(&pkg);
            for f in &findings {
                println!("{:?} {}: {}", f.severity, f.rule, f.message);
            }
            println!("{} findings", findings.len());
            Ok(())
        }
        "checkpkg" => {
            if !need(rest, 2) {
                usage();
            }
            let text = std::fs::read_to_string(&rest[0]).map_err(|e| e.to_string())?;
            let e = pc::parse_pkginfo(&text);
            let (ver, rel) = e.version.rsplit_once('-').unwrap_or((&e.version, "1"));
            let meta = pc::PkgMeta {
                pkgname: e.name,
                pkgver: ver.to_string(),
                pkgrel: rel.to_string(),
                arch: e.arch,
                license: e.licenses,
                depend: e.depends,
                has_pkginfo: true,
            };
            let mut files = Vec::new();
            for line in std::fs::read_to_string(&rest[1])
                .map_err(|e| e.to_string())?
                .lines()
            {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                let mut it = line.splitn(2, ' ');
                let mode = u32::from_str_radix(it.next().unwrap_or("0"), 8).unwrap_or(0);
                if let Some(path) = it.next() {
                    files.push(pc::PkgFile {
                        path: path.to_string(),
                        mode,
                        is_dir: path.ends_with('/'),
                        symlink_target: None,
                    });
                }
            }
            let findings = pc::check_package(&meta, &files);
            for f in &findings {
                println!("{:?} {}: {}", f.severity, f.check, f.message);
            }
            println!("{} findings", findings.len());
            Ok(())
        }
        "siglevel" => {
            // siglevel [pacman.conf] — print effective signature levels.
            let conf_path = rest
                .first()
                .cloned()
                .unwrap_or_else(|| "/etc/pacman.conf".to_string());
            let text = std::fs::read_to_string(&conf_path).map_err(|e| e.to_string())?;
            let levels = pc::resolve_siglevels(&text).map_err(|e| e.to_string())?;
            println!("{}", pc::render_siglevels(&levels));
            Ok(())
        }
        "vercmp" => {
            if !need(rest, 2) {
                usage();
            }
            // pacman-contrib vercmp: compare two version strings.
            use std::cmp::Ordering::*;
            match pc::vercmp(&rest[0], &rest[1]) {
                Less => println!("{} < {}", rest[0], rest[1]),
                Equal => println!("{} = {}", rest[0], rest[1]),
                Greater => println!("{} > {}", rest[0], rest[1]),
            }
            Ok(())
        }
        // Localdb-backed queries delegate to the native sigmaos-pacman
        // engine (pacman -Qk / -Qtd / -T equivalents).
        "verify" | "orphans" => {
            let sub = if cmd == "verify" { "verify" } else { "orphans" };
            run_pacman(&[sub])
        }
        "missingdeps" => {
            // pacman -T over every installed package.
            let names = pacman_output(&["list"])?;
            let specs: Vec<&str> = names
                .lines()
                .filter_map(|l| l.split_whitespace().next())
                .collect();
            if specs.is_empty() {
                println!("no packages installed");
                return Ok(());
            }
            let mut argv = vec!["check"];
            argv.extend(specs);
            run_pacman(&argv)
        }
        _ => usage(),
    }
}

/// Locate the sigmaos-pacman binary (SIGMAOS_PACMAN or PATH).
fn pacman_bin() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("SIGMAOS_PACMAN") {
        return Ok(PathBuf::from(p));
    }
    Ok(PathBuf::from("sigmaos-pacman"))
}

/// Run `sigmaos-pacman <args>` inheriting stdio; error on failure.
fn run_pacman(args: &[&str]) -> Result<(), String> {
    let status = std::process::Command::new(pacman_bin()?)
        .args(args)
        .status()
        .map_err(|e| format!("cannot run sigmaos-pacman: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("sigmaos-pacman {} exited with {status}", args[0]))
    }
}

/// Run `sigmaos-pacman <args>` capturing stdout as a String.
fn pacman_output(args: &[&str]) -> Result<String, String> {
    let out = std::process::Command::new(pacman_bin()?)
        .args(args)
        .output()
        .map_err(|e| format!("cannot run sigmaos-pacman: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "sigmaos-pacman {} exited with {}",
            args[0], out.status
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}
