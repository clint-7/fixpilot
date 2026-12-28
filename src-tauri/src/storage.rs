use crate::model::*;
use std::fs;
use std::path::{Path, PathBuf};

pub fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str::<T>(&text).ok()
}

/// Write JSON atomically: write to a temporary file, then rename over the old file.
pub fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Could not create folder {}: {}", parent.display(), e))?;
    }
    let json = serde_json::to_string_pretty(value).map_err(|e| format!("Could not encode JSON: {}", e))?;
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, &json).is_ok() && fs::rename(&tmp, path).is_ok() {
        return Ok(());
    }
    // Windows can refuse a rename when the destination is open; fall back to a direct write.
    let _ = fs::remove_file(&tmp);
    fs::write(path, json.as_bytes()).map_err(|e| format!("Could not save {}: {}", path.display(), e))
}

fn fmt_duration_secs(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{} h {} min", h, m)
    } else if m > 0 {
        format!("{} min {} s", m, s)
    } else {
        format!("{} s", s)
    }
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn report_to_markdown(saved: &SavedReport) -> String {
    let r = &saved.report;
    let mut out = String::new();
    out.push_str("# FixPilot Diagnostic Report\n\n");
    out.push_str(&format!("- Generated: {}\n", r.generated_at));
    out.push_str(&format!("- Platform: {}\n", r.platform));
    if let Some(m) = &saved.machine {
        out.push_str(&format!("- Computer: {}\n", m));
    }
    out.push_str(&format!("- Checks run: {}\n", r.checks_run));
    out.push_str(&format!(
        "- Summary: {} critical, {} warning, {} info | {} confirmed, {} potential\n\n",
        r.summary.critical, r.summary.warning, r.summary.info, r.summary.confirmed, r.summary.potential
    ));
    out.push_str("## Monitoring window\n\n");
    out.push_str(&format!(
        "- Samples: {} over {}\n- CPU: avg {:.1}%, peak {:.1}%\n- Memory: avg {:.1}%, peak {:.1}%\n",
        r.monitoring.sample_count,
        fmt_duration_secs(r.monitoring.window_seconds),
        r.monitoring.cpu_avg_percent,
        r.monitoring.cpu_max_percent,
        r.monitoring.mem_avg_percent,
        r.monitoring.mem_max_percent
    ));
    if let Some(t) = r.monitoring.cpu_temp_max_c {
        out.push_str(&format!("- Peak CPU temperature: {:.1} °C\n", t));
    }
    if let Some(t) = r.monitoring.gpu_temp_max_c {
        out.push_str(&format!("- Peak GPU temperature: {:.1} °C\n", t));
    }
    out.push_str("\n## Findings\n\n");
    if r.findings.is_empty() {
        out.push_str("No problems were found in the checks that had enough data.\n\n");
    }
    for (i, f) in r.findings.iter().enumerate() {
        out.push_str(&format!("### {}. {} [{} / {}]\n\n", i + 1, f.title, f.severity.to_uppercase(), f.classification));
        out.push_str(&format!("- Component: {}\n- Confidence: {}%\n- Time: {}\n\n", f.component, f.confidence, f.timestamp));
        out.push_str(&format!("{}\n\n", f.description));
        if !f.evidence.is_empty() {
            out.push_str("**Evidence**\n\n");
            for e in &f.evidence {
                out.push_str(&format!("- {}\n", e));
            }
            out.push('\n');
        }
        if !f.possible_causes.is_empty() {
            out.push_str("**Possible causes**\n\n");
            for c in &f.possible_causes {
                out.push_str(&format!("- {}\n", c));
            }
            out.push('\n');
        }
        if !f.recommended_actions.is_empty() {
            out.push_str("**Recommended actions**\n\n");
            for a in &f.recommended_actions {
                out.push_str(&format!("- {}\n", a));
            }
            out.push('\n');
        }
    }
    if !r.data_gaps.is_empty() {
        out.push_str("## Data limits\n\n");
        for g in &r.data_gaps {
            out.push_str(&format!("- {}\n", g));
        }
        out.push('\n');
    }
    out.push_str("---\nGenerated locally by FixPilot. No data was uploaded.\n");
    out
}

pub fn report_to_html(saved: &SavedReport) -> String {
    let r = &saved.report;
    let mut out = String::new();
    out.push_str("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>FixPilot Diagnostic Report</title><style>");
    out.push_str("body{font-family:Segoe UI,system-ui,sans-serif;max-width:900px;margin:32px auto;padding:0 20px;color:#0f172a;line-height:1.5}h1{margin-bottom:4px}.meta{color:#475569;font-size:14px}.finding{border:1px solid #cbd5e1;border-left-width:6px;border-radius:10px;padding:14px 18px;margin:16px 0}.critical{border-left-color:#dc2626}.warning{border-left-color:#d97706}.info{border-left-color:#2563eb}.badge{display:inline-block;font-size:12px;font-weight:600;padding:2px 8px;border-radius:999px;background:#e2e8f0;margin-right:6px}ul{margin:6px 0 10px 20px}footer{margin-top:28px;color:#64748b;font-size:13px}code{background:#f1f5f9;padding:1px 4px;border-radius:4px}");
    out.push_str("</style></head><body>");
    out.push_str("<h1>FixPilot Diagnostic Report</h1>");
    out.push_str(&format!("<p class=\"meta\">Generated {} &middot; Platform {} &middot; {} checks</p>", html_escape(&r.generated_at), html_escape(&r.platform), r.checks_run));
    if let Some(m) = &saved.machine {
        out.push_str(&format!("<p class=\"meta\">Computer: {}</p>", html_escape(m)));
    }
    out.push_str(&format!(
        "<p><span class=\"badge\">{} critical</span><span class=\"badge\">{} warning</span><span class=\"badge\">{} info</span><span class=\"badge\">{} confirmed</span><span class=\"badge\">{} potential</span></p>",
        r.summary.critical, r.summary.warning, r.summary.info, r.summary.confirmed, r.summary.potential
    ));
    if r.findings.is_empty() {
        out.push_str("<p>No problems were found in the checks that had enough data.</p>");
    }
    for f in &r.findings {
        let cls = if f.severity == "critical" { "critical" } else if f.severity == "warning" { "warning" } else { "info" };
        out.push_str(&format!("<div class=\"finding {}\">", cls));
        out.push_str(&format!("<h2>{}</h2>", html_escape(&f.title)));
        out.push_str(&format!(
            "<p><span class=\"badge\">{}</span><span class=\"badge\">{}</span>Component: {} &middot; Confidence: {}%</p>",
            html_escape(&f.severity.to_uppercase()),
            html_escape(&f.classification),
            html_escape(&f.component),
            f.confidence
        ));
        out.push_str(&format!("<p>{}</p>", html_escape(&f.description)));
        let section = |title: &str, items: &[String]| -> String {
            if items.is_empty() {
                return String::new();
            }
            let mut s = format!("<strong>{}</strong><ul>", title);
            for i in items {
                s.push_str(&format!("<li>{}</li>", html_escape(i)));
            }
            s.push_str("</ul>");
            s
        };
        out.push_str(&section("Evidence", &f.evidence));
        out.push_str(&section("Possible causes", &f.possible_causes));
        out.push_str(&section("Recommended actions", &f.recommended_actions));
        out.push_str("</div>");
    }
    if !r.data_gaps.is_empty() {
        out.push_str("<h2>Data limits</h2>");
        out.push_str(&section_list(&r.data_gaps));
    }
    out.push_str("<footer>Generated locally by FixPilot. No data was uploaded.</footer></body></html>");
    out
}

fn section_list(items: &[String]) -> String {
    let mut s = String::from("<ul>");
    for i in items {
        s.push_str(&format!("<li>{}</li>", html_escape(i)));
    }
    s.push_str("</ul>");
    s
}

/// Write an exported report to `dest`, or to `<data_dir>/exports` when no destination is given.
pub fn export_report_file(saved: &SavedReport, format: &str, dest: Option<&str>, exports_dir: &Path) -> Result<String, String> {
    let (ext, content) = match format {
        "json" => ("json", serde_json::to_string_pretty(saved).map_err(|e| e.to_string())?),
        "markdown" | "md" => ("md", report_to_markdown(saved)),
        "html" => ("html", report_to_html(saved)),
        other => return Err(format!("Unknown export format: {}", other)),
    };
    let path: PathBuf = match dest {
        Some(d) if !d.trim().is_empty() => {
            let mut p = PathBuf::from(d);
            if p.extension().is_none() {
                p.set_extension(ext);
            }
            p
        }
        _ => {
            fs::create_dir_all(exports_dir).map_err(|e| format!("Could not create export folder: {}", e))?;
            let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
            let id_short: String = saved.id.chars().take(8).collect();
            exports_dir.join(format!("FixPilot-Report-{}-{}.{}", stamp, id_short, ext))
        }
    };
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("Could not create folder {}: {}", parent.display(), e))?;
        }
    }
    fs::write(&path, content).map_err(|e| format!("Could not write {}: {}", path.display(), e))?;
    Ok(path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_report() -> SavedReport {
        let finding = Finding {
            id: "f1".into(),
            rule_id: "cpu-temperature".into(),
            title: "CPU <temperature> is high & rising".into(),
            description: "Description".into(),
            severity: "warning".into(),
            classification: "warning".into(),
            component: "CPU".into(),
            evidence: vec!["85 °C".into()],
            possible_causes: vec!["Dust".into()],
            recommended_actions: vec!["Clean".into()],
            confidence: 80,
            timestamp: "2026-01-01T00:00:00Z".into(),
        };
        SavedReport {
            id: "report-12345678".into(),
            generated_at: "2026-01-01T00:00:00Z".into(),
            platform: "windows".into(),
            machine: Some("PC".into()),
            report: DiagnosticReport { id: "r1".into(), generated_at: "2026-01-01T00:00:00Z".into(), platform: "windows".into(), findings: vec![finding], summary: DiagnosticSummary { warning: 1, confirmed: 0, potential: 1, ..Default::default() }, checks_run: 13, data_gaps: vec![], monitoring: MonitoringSummary::default() },
        }
    }

    #[test]
    fn markdown_export_contains_finding_sections() {
        let md = report_to_markdown(&sample_report());
        assert!(md.contains("# FixPilot Diagnostic Report"));
        assert!(md.contains("CPU <temperature> is high & rising"));
        assert!(md.contains("**Evidence**"));
        assert!(md.contains("**Recommended actions**"));
    }

    #[test]
    fn html_export_escapes_html() {
        let html = report_to_html(&sample_report());
        assert!(html.contains("CPU &lt;temperature&gt; is high &amp; rising"));
        assert!(!html.contains("<temperature>"));
    }

    #[test]
    fn export_writes_all_formats() {
        let dir = std::env::temp_dir().join(format!("fixpilot-test-{}", uuid::Uuid::new_v4()));
        let saved = sample_report();
        for fmt in ["json", "markdown", "html"] {
            let p = export_report_file(&saved, fmt, None, &dir).unwrap();
            let content = std::fs::read_to_string(&p).unwrap();
            assert!(!content.is_empty());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
