use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs, process};

#[derive(Debug, Clone)]
struct Platform {
    id: String,
    title: String,
    icon: String,
}

#[derive(Debug, Clone)]
struct Category {
    id: String,
    title: String,
}

#[derive(Debug, Clone)]
struct Project {
    name: String,
    url: String,
    category: String,
    license: String,
    platforms: Vec<String>,
    summary: String,
    details: String,
}

#[derive(Debug, Default)]
struct Catalog {
    platforms: Vec<Platform>,
    categories: Vec<Category>,
    projects: Vec<Project>,
}

enum TomlValue {
    Str(String),
    Array(Vec<String>),
}

/// Minimal strict TOML parser for `data/projects.toml` (`[[sections]]`, strings, `"""..."""`, arrays).
fn parse_catalog(input: &str) -> Result<Catalog, String> {
    let mut catalog = Catalog::default();
    let mut section: Option<String> = None;
    let mut fields: HashMap<String, TomlValue> = HashMap::new();
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        skip_ws_and_comments(&chars, &mut i, true);
        if i >= len {
            break;
        }
        if i + 1 < len && chars[i] == '[' && chars[i + 1] == '[' {
            flush_section(section.as_deref(), &mut fields, &mut catalog)?;
            i += 2;
            let start = i;
            while i + 1 < len && !(chars[i] == ']' && chars[i + 1] == ']') {
                i += 1;
            }
            if i + 1 >= len {
                return Err("unclosed [[section]] header".into());
            }
            section = Some(chars[start..i].iter().collect::<String>().trim().into());
            i += 2;
            continue;
        }

        let key_start = i;
        while i < len && !matches!(chars[i], '=' | '\n') {
            i += 1;
        }
        if i >= len || chars[i] != '=' {
            return Err(format!("expected `=` near char offset {key_start}"));
        }
        let key: String = chars[key_start..i].iter().collect::<String>().trim().into();
        i += 1;
        while i < len && matches!(chars[i], ' ' | '\t') {
            i += 1;
        }
        if i >= len {
            return Err(format!("unexpected EOF after `{key} =`"));
        }

        let val = if i + 2 < len && chars[i..i + 3] == ['"', '"', '"'] {
            i += 3;
            if i < len && chars[i] == '\r' {
                i += 1;
            }
            if i < len && chars[i] == '\n' {
                i += 1;
            }
            TomlValue::Str(parse_string(&chars, &mut i, true)?)
        } else if chars[i] == '"' {
            i += 1;
            TomlValue::Str(parse_string(&chars, &mut i, false)?)
        } else if chars[i] == '[' {
            i += 1;
            TomlValue::Array(parse_array(&chars, &mut i)?)
        } else {
            return Err(format!("unsupported value syntax for key `{key}`"));
        };
        fields.insert(key, val);
    }

    flush_section(section.as_deref(), &mut fields, &mut catalog)?;
    validate_catalog(&catalog)?;
    Ok(catalog)
}

fn skip_ws_and_comments(chars: &[char], i: &mut usize, allow_newlines: bool) {
    while *i < chars.len() {
        match chars[*i] {
            ' ' | '\t' => *i += 1,
            '\r' | '\n' if allow_newlines => *i += 1,
            '#' => {
                while *i < chars.len() && chars[*i] != '\n' {
                    *i += 1;
                }
            }
            _ => break,
        }
    }
}

fn flush_section(
    section: Option<&str>,
    fields: &mut HashMap<String, TomlValue>,
    catalog: &mut Catalog,
) -> Result<(), String> {
    let Some(sec) = section else {
        return Ok(());
    };
    let take_str = |f: &mut HashMap<String, TomlValue>, k: &str, opt: bool| -> Result<String, String> {
        match f.remove(k) {
            Some(TomlValue::Str(s)) => Ok(s),
            Some(_) => Err(format!("expected string for `{k}` in [[{sec}]]")),
            None if opt => Ok(String::new()),
            None => Err(format!("missing required field `{k}` in [[{sec}]]")),
        }
    };
    let take_arr = |f: &mut HashMap<String, TomlValue>, k: &str| -> Result<Vec<String>, String> {
        match f.remove(k) {
            Some(TomlValue::Array(a)) => Ok(a),
            Some(_) => Err(format!("expected array for `{k}` in [[{sec}]]")),
            None => Err(format!("missing required field `{k}` in [[{sec}]]")),
        }
    };

    match sec {
        "platforms" => catalog.platforms.push(Platform {
            id: take_str(fields, "id", false)?,
            title: take_str(fields, "title", false)?,
            icon: take_str(fields, "icon", false)?,
        }),
        "categories" => catalog.categories.push(Category {
            id: take_str(fields, "id", false)?,
            title: take_str(fields, "title", false)?,
        }),
        "projects" => catalog.projects.push(Project {
            name: take_str(fields, "name", false)?,
            url: take_str(fields, "url", false)?,
            category: take_str(fields, "category", false)?,
            license: take_str(fields, "license", false)?,
            platforms: take_arr(fields, "platforms")?,
            summary: take_str(fields, "summary", false)?,
            details: take_str(fields, "details", true)?,
        }),
        other => return Err(format!("unknown section `[[{other}]]`")),
    }
    fields.clear();
    Ok(())
}

fn parse_string(chars: &[char], i: &mut usize, multiline: bool) -> Result<String, String> {
    let mut out = String::new();
    while *i < chars.len() {
        if multiline && *i + 2 < chars.len() && chars[*i..*i + 3] == ['"', '"', '"'] {
            *i += 3;
            return Ok(out);
        }
        let ch = chars[*i];
        *i += 1;
        match ch {
            '"' if !multiline => return Ok(out),
            '\n' if !multiline => return Err("unterminated single-line string".into()),
            '\\' => {
                if *i >= chars.len() {
                    return Err("unterminated escape sequence".into());
                }
                let esc = chars[*i];
                *i += 1;
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    other if multiline => {
                        out.push('\\');
                        out.push(other);
                    }
                    other => return Err(format!("unsupported escape `\\{other}`")),
                }
            }
            other => out.push(other),
        }
    }
    Err("unterminated string".into())
}

fn parse_array(chars: &[char], i: &mut usize) -> Result<Vec<String>, String> {
    let mut items = Vec::new();
    loop {
        while *i < chars.len() && matches!(chars[*i], ' ' | '\t' | '\r' | '\n' | ',') {
            *i += 1;
        }
        skip_ws_and_comments(chars, i, true);
        if *i >= chars.len() {
            return Err("unterminated array".into());
        }
        if chars[*i] == ']' {
            *i += 1;
            return Ok(items);
        }
        if chars[*i] != '"' {
            return Err(format!("expected string in array, found `{}`", chars[*i]));
        }
        *i += 1;
        items.push(parse_string(chars, i, false)?);
    }
}

fn validate_catalog(catalog: &Catalog) -> Result<(), String> {
    let mut plat_ids = HashSet::new();
    for p in &catalog.platforms {
        if p.id.trim().is_empty() || p.title.trim().is_empty() || p.icon.trim().is_empty() {
            return Err(format!("platform `{}` has empty id, title, or icon", p.id));
        }
        if !plat_ids.insert(p.id.as_str()) {
            return Err(format!("duplicate platform id `{}`", p.id));
        }
    }

    let mut cat_ids = HashSet::new();
    for c in &catalog.categories {
        if c.id.trim().is_empty() || c.title.trim().is_empty() {
            return Err(format!("category `{}` has empty id or title", c.id));
        }
        if !cat_ids.insert(c.id.as_str()) {
            return Err(format!("duplicate category id `{}`", c.id));
        }
    }

    let (mut seen_names, mut seen_urls) = (HashSet::new(), HashSet::new());
    for p in &catalog.projects {
        if p.name.trim().is_empty() {
            return Err("project has empty `name`".into());
        }
        if !seen_names.insert(p.name.trim().to_lowercase()) {
            return Err(format!("duplicate project name `{}`", p.name));
        }
        if !(p.url.starts_with("https://") || p.url.starts_with("http://")) {
            return Err(format!(
                "project `{}` has invalid url `{}` (must start with https:// or http://)",
                p.name, p.url
            ));
        }
        if !seen_urls.insert(p.url.trim()) {
            return Err(format!("duplicate project url `{}` (in `{}`)", p.url, p.name));
        }
        if p.summary.trim().is_empty() {
            return Err(format!("project `{}` has empty `summary`", p.name));
        }
        if !cat_ids.contains(p.category.as_str()) {
            return Err(format!("project `{}` references unknown category `{}`", p.name, p.category));
        }
        if !matches!(p.license.as_str(), "open_source" | "closed_source") {
            return Err(format!(
                "project `{}` has invalid license `{}` (expected `open_source` or `closed_source`)",
                p.name, p.license
            ));
        }
        if p.platforms.is_empty() {
            return Err(format!("project `{}` must specify at least one platform", p.name));
        }
        let mut proj_plats = HashSet::new();
        for pid in &p.platforms {
            if !plat_ids.contains(pid.as_str()) {
                return Err(format!("project `{}` references unknown platform `{pid}`", p.name));
            }
            if !proj_plats.insert(pid.as_str()) {
                return Err(format!("project `{}` lists duplicate platform `{pid}`", p.name));
            }
        }
    }
    Ok(())
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

fn write_filter_group(
    out: &mut String,
    label: &str,
    attr: &str,
    span_md: bool,
    items: &[(&str, &str, Option<&str>)],
) {
    let md_attr = if span_md { " markdown=\"span\"" } else { "" };
    let _ = writeln!(out, "<div class=\"aw-filter-label\">{label}</div>");
    let _ = writeln!(out, "<div class=\"aw-chip-group\"{md_attr}>");
    let _ = writeln!(out, "<button type=\"button\" class=\"aw-chip is-active\" data-filter-{attr}=\"all\">全部</button>");
    for (id, title, icon) in items {
        let (eid, etitle) = (esc(id), esc(title));
        match icon {
            Some(ic) => {
                let _ = writeln!(
                    out,
                    "<button type=\"button\" class=\"aw-chip\" data-filter-{attr}=\"{eid}\" title=\"{etitle}\">{ic}<span>{etitle}</span></button>"
                );
            }
            None => {
                let _ = writeln!(
                    out,
                    "<button type=\"button\" class=\"aw-chip\" data-filter-{attr}=\"{eid}\">{etitle}</button>"
                );
            }
        }
    }
    out.push_str("</div>\n<div class=\"aw-toolbar-divider\"></div>\n");
}

fn render_zensical_page(catalog: &Catalog) -> String {
    let plat_map: HashMap<&str, &Platform> = catalog.platforms.iter().map(|p| (p.id.as_str(), p)).collect();
    let cat_map: HashMap<&str, &Category> = catalog.categories.iter().map(|c| (c.id.as_str(), c)).collect();

    let mut platforms = catalog.platforms.clone();
    platforms.sort_by_key(|a| a.title.to_lowercase());

    let mut categories = catalog.categories.clone();
    categories.sort_by_key(|a| a.id.to_lowercase());

    let mut projects = catalog.projects.clone();
    projects.sort_by_key(|a| a.name.to_lowercase());

    let total = projects.len();
    let mut out = String::with_capacity(32 * 1024);

    out.push_str(
        "---\n\
         title: Awesome Project List\n\
         icon: lucide/sparkles\n\
         hide:\n\
         \x20\x20- navigation\n\
         \x20\x20- toc\n\
         ---\n\n\
         <!-- Generated from data/projects.toml by `cargo run --release`. Do not edit manually. -->\n\n\
         # Awesome Project List\n\n\
         <div id=\"aw-projects-app\" data-count-template=\"共 {shown} / {total} 项\" markdown=\"block\">\n\n",
    );

    out.push_str("<svg aria-hidden=\"true\" style=\"position:absolute;width:0;height:0;overflow:hidden\"><defs>");
    for p in &platforms {
        let _ = write!(out, "<symbol id=\"aw-i-{}\"></symbol>", esc(&p.id));
    }
    out.push_str("</defs></svg>\n\n<div class=\"aw-toolbar\" markdown=\"block\">\n");

    let plat_items: Vec<_> = platforms
        .iter()
        .map(|p| (p.id.as_str(), p.title.as_str(), Some(p.icon.as_str())))
        .collect();
    write_filter_group(&mut out, "平台", "platform", true, &plat_items);

    let cat_items: Vec<_> = categories
        .iter()
        .map(|c| (c.id.as_str(), c.title.as_str(), None))
        .collect();
    write_filter_group(&mut out, "分类", "category", false, &cat_items);

    write_filter_group(
        &mut out,
        "授权",
        "license",
        false,
        &[("open_source", "开源", None), ("closed_source", "闭源", None)],
    );

    let _ = writeln!(
        out,
        "<div class=\"aw-search-bar\">\
         <input type=\"search\" class=\"aw-search-input\" data-filter-search placeholder=\"搜索项目名称、简介或详情…\" aria-label=\"搜索项目名称、简介或详情…\" />\
         <span class=\"aw-count\" data-filter-count>共 {total} / {total} 项</span>\
         </div>\n</div>\n"
    );

    out.push_str(
        "<div class=\"aw-table-wrap\" markdown=\"block\">\n\
         <table class=\"aw-table\" markdown=\"block\">\n\
         <thead><tr><th>项目名称</th><th>支持平台</th><th>分类与授权</th><th>简介与详情</th></tr></thead>\n\
         <tbody markdown=\"block\">\n",
    );

    for p in &projects {
        let cat_title = cat_map.get(p.category.as_str()).map_or(p.category.as_str(), |c| c.title.as_str());
        let (lic_label, lic_cls) = if p.license == "open_source" {
            ("开源", "aw-license-open")
        } else {
            ("闭源", "aw-license-closed")
        };

        let mut row_plats = p.platforms.clone();
        row_plats.sort_by_key(|id| plat_map.get(id.as_str()).map(|pl| pl.title.to_lowercase()));

        let mut meta = vec![p.category.as_str()];
        for pid in &row_plats {
            meta.push(pid.as_str());
            if let Some(pl) = plat_map.get(pid.as_str()) {
                meta.push(pl.title.as_str());
            }
        }

        let _ = writeln!(
            out,
            "<tr class=\"aw-row\" data-platforms=\"{}\" data-category=\"{}\" data-license=\"{}\" data-search=\"{}\" markdown=\"block\">",
            esc(&row_plats.join(",")),
            esc(&p.category),
            esc(&p.license),
            esc(&meta.join(" ").to_lowercase()),
        );
        let _ = writeln!(
            out,
            "<td class=\"aw-col-name\"><a href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\">{}</a></td>",
            esc(&p.url),
            esc(&p.name),
        );

        out.push_str("<td class=\"aw-col-plats\"><div class=\"aw-plat-list\">");
        for pid in &row_plats {
            if let Some(pl) = plat_map.get(pid.as_str()) {
                let (eid, etitle) = (esc(&pl.id), esc(&pl.title));
                let _ = write!(
                    out,
                    "<button type=\"button\" class=\"aw-plat-badge\" data-row-platform=\"{eid}\" title=\"{etitle}\" aria-label=\"{etitle}\">\
                     <svg aria-hidden=\"true\"><use href=\"#aw-i-{eid}\"/></svg></button>"
                );
            }
        }
        out.push_str("</div></td>\n");

        let _ = writeln!(
            out,
            "<td class=\"aw-col-meta\"><div class=\"aw-meta-badges\">\
             <button type=\"button\" class=\"aw-cat-badge\" data-row-category=\"{}\">{}</button>\
             <span class=\"aw-license-badge {lic_cls}\">{lic_label}</span>\
             </div></td>",
            esc(&p.category),
            esc(cat_title),
        );

        let _ = writeln!(
            out,
            "<td class=\"aw-col-desc\" markdown=\"block\">\n<p class=\"aw-summary\">{}</p>",
            esc(&p.summary),
        );
        if !p.details.trim().is_empty() {
            out.push_str("\n<div class=\"aw-details\" markdown=\"block\">\n\n??? info \"Details\"\n\n");
            for line in p.details.trim().lines() {
                if !line.trim().is_empty() {
                    out.push_str("    ");
                    out.push_str(line);
                }
                out.push('\n');
            }
            out.push_str("\n</div>\n");
        }
        out.push_str("</td>\n</tr>\n");
    }

    out.push_str(
        "<tr class=\"aw-empty-row aw-hidden\"><td colspan=\"4\">没有符合筛选条件的项目</td></tr>\n\
         </tbody>\n</table>\n</div>\n\n</div>\n",
    );
    out
}

fn run() -> Result<(), String> {
    let (mut check_only, mut root) = (false, None);
    for arg in env::args().skip(1) {
        if arg == "--check" {
            check_only = true;
        } else if root.is_none() {
            root = Some(PathBuf::from(arg));
        } else {
            return Err(format!("unexpected argument `{arg}`"));
        }
    }

    let root = root.unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let data_path = root.join("data/projects.toml");
    let raw = fs::read_to_string(&data_path).map_err(|e| format!("failed to read {}: {e}", data_path.display()))?;
    let catalog = parse_catalog(&raw)?;

    if check_only {
        println!(
            "OK: {} is valid ({} projects, {} platforms, {} categories).",
            data_path.display(),
            catalog.projects.len(),
            catalog.platforms.len(),
            catalog.categories.len(),
        );
        return Ok(());
    }

    let index_path = root.join("docs/index.md");
    write_if_changed(&index_path, &render_zensical_page(&catalog))?;
    println!(
        "Generated {} from {} ({} projects, {} platforms, {} categories).",
        index_path.display(),
        data_path.display(),
        catalog.projects.len(),
        catalog.platforms.len(),
        catalog.categories.len(),
    );
    Ok(())
}

fn write_if_changed(path: &Path, content: &str) -> Result<(), String> {
    if fs::read_to_string(path).is_ok_and(|s| s == content) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }
    fs::write(path, content).map_err(|e| format!("failed to write {}: {e}", path.display()))
}

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "[[platforms]]\nid = \"windows\"\ntitle = \"Windows\"\nicon = \":fontawesome-brands-windows:\"\n\
                        [[categories]]\nid = \"cli\"\ntitle = \"命令行\"\n";

    #[test]
    fn parses_multiline_details_and_renders_sprite_use() {
        let sample = format!(
            "{BASE}[[projects]]\nname = \"BBDown\"\nurl = \"https://github.com/nilaoda/BBDown/releases/latest\"\n\
             category = \"cli\"\nlicense = \"open_source\"\nplatforms = [\"windows\"]\nsummary = \"命令行下载器\"\n\
             details = \"\"\"\n> Bilibili Downloader\n\n```batch\nBBDown --work-dir \"D:\\\\Downloads\"\n```\n\"\"\"\n"
        );
        let catalog = parse_catalog(&sample).unwrap();
        assert!(catalog.projects[0].details.contains(r#"D:\Downloads"#));

        let page = render_zensical_page(&catalog);
        assert!(page.contains("??? info \"Details\""));
        assert_eq!(page.matches(":fontawesome-brands-windows:").count(), 1);
        assert!(page.contains("<use href=\"#aw-i-windows\"/>"));
        assert!(!page.contains("data-search=\"bbdown"));
    }

    #[test]
    fn rejects_invalid_entries() {
        let entry = |name, url, extra| {
            format!(
                "[[projects]]\nname = \"{name}\"\nurl = \"{url}\"\ncategory = \"cli\"\n{extra}\
                 platforms = [\"windows\"]\nsummary = \"s\"\n"
            )
        };
        let lic = "license = \"open_source\"\n";
        assert!(parse_catalog(&format!("{BASE}{}{}", entry("Foo", "https://a.test", lic), entry("foo", "https://b.test", lic))).unwrap_err().contains("duplicate project name"));
        assert!(parse_catalog(&format!("{BASE}{}{}", entry("Foo", "https://a.test", lic), entry("Bar", "https://a.test", lic))).unwrap_err().contains("duplicate project url"));
        assert!(parse_catalog(&format!("{BASE}{}", entry("Foo", "ftp://a.test", lic))).unwrap_err().contains("invalid url"));
        assert!(parse_catalog(&format!("{BASE}{}", entry("Foo", "https://a.test", ""))).unwrap_err().contains("missing required field `license`"));
    }

    #[test]
    fn validates_real_projects_toml() {
        let raw = fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/projects.toml")).unwrap();
        let catalog = parse_catalog(&raw).unwrap();
        assert!(catalog.projects.len() >= 38);
        assert!(catalog.projects.iter().all(|p| !p.details.trim().is_empty()));
    }
}
