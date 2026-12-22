/// Generates the JavaScript payload for **Distill Mode** (the Sāra Reader — PDF 1 p.7).
/// Strips ads, cookie banners, sidebars, and clutter into a calm serif reading column
/// on Warm Cotton (`#F9F7F3`) or Ink Slate (`#111315`) with `DISTILLED` + Soft Sage dot.
pub fn distill_toggle_js(is_dark: bool) -> String {
    let (bg, fg, muted, line, accent, sage) = if is_dark {
        ("#111315", "#F9F7F3", "#A09B92", "#262A30", "#DFA63B", "#8FB3A2")
    } else {
        ("#F9F7F3", "#111315", "#5A554D", "#E5DFD3", "#8F5E00", "#4A6B5D")
    };

    format!(
        r#"(() => {{
  const ID = '__sara_distill_overlay__';
  const existing = document.getElementById(ID);
  if (existing) {{
    existing.remove();
    document.documentElement.style.overflow = '';
    return 'off';
  }}

  const pickRoot = () =>
    document.querySelector('article') ||
    document.querySelector('main') ||
    document.querySelector('[role="main"]') ||
    document.body;

  const root = pickRoot();
  const clone = root.cloneNode(true);
  clone.querySelectorAll(
    'script, style, noscript, iframe, nav, header, footer, aside, form, button, svg, ' +
    '[role="navigation"], [role="banner"], [role="complementary"], [class*="cookie"], ' +
    '[class*="subscribe"], [class*="banner"], [class*="ad-"], [class*="ads"], ' +
    '[id*="cookie"], [id*="ad-"], [id*="sidebar"], [class*="trending"], [class*="related"]'
  ).forEach(el => el.remove());

  const titleEl = document.querySelector('h1') || document.querySelector('title');
  const titleText = (titleEl && titleEl.innerText || document.title || 'Distilled').trim();
  const rawText = (clone.innerText || '').trim();
  const words = rawText ? rawText.split(/\s+/).length : 0;
  const mins = Math.max(1, Math.round(words / 220));

  const paras = Array.from(clone.querySelectorAll('h2, h3, p, blockquote, li'))
    .map(el => {{
      const txt = (el.innerText || '').trim();
      if (txt.length < 2) return null;
      return {{ tag: el.tagName.toLowerCase(), text: txt }};
    }})
    .filter(Boolean);

  const overlay = document.createElement('div');
  overlay.id = ID;
  overlay.style.cssText = `
    position: fixed; inset: 0; z-index: 2147483647;
    background: {bg}; color: {fg}; overflow-y: auto;
    font-family: "Source Serif 4", Georgia, "Times New Roman", serif;
    -webkit-font-smoothing: antialiased;
  `;

  const header = document.createElement('div');
  header.style.cssText = `
    position: sticky; top: 0; display: flex; align-items: center; justify-content: space-between;
    max-width: 720px; margin: 0 auto; padding: 20px 28px;
    background: {bg}; border-bottom: 1px solid {line};
    font-family: "Segoe UI Variable", "Segoe UI", system-ui, sans-serif;
  `;
  header.innerHTML = `
    <span style="font-size:11px;font-weight:600;letter-spacing:0.12em;color:{accent};">DISTILLED</span>
    <span style="display:flex;align-items:center;gap:14px;">
      <span style="width:8px;height:8px;border-radius:999px;background:{sage};display:inline-block;"></span>
      <button id="__sara_distill_close__" style="border:1px solid {line};background:transparent;color:{muted};padding:4px 10px;border-radius:6px;cursor:pointer;font-size:12px;">Exit</button>
    </span>
  `;

  const article = document.createElement('div');
  article.style.cssText = 'max-width: 680px; margin: 0 auto; padding: 44px 28px 96px;';

  const h1 = document.createElement('h1');
  h1.textContent = titleText;
  h1.style.cssText = 'font-size: 36px; line-height: 1.18; font-weight: 600; margin: 0 0 10px; letter-spacing: -0.02em;';

  const meta = document.createElement('div');
  meta.textContent = `${{mins}} min read`;
  meta.style.cssText = `font-family: "Segoe UI Variable", "Segoe UI", sans-serif; font-size: 13px; color: {muted}; margin-bottom: 34px;`;

  article.appendChild(h1);
  article.appendChild(meta);

  if (paras.length === 0) {{
    const fallback = document.createElement('p');
    fallback.textContent = rawText || 'Nothing to distill on this page.';
    fallback.style.cssText = 'font-size: 18px; line-height: 1.65; white-space: pre-wrap;';
    article.appendChild(fallback);
  }} else {{
    for (const item of paras) {{
      const el = document.createElement(item.tag === 'li' ? 'p' : item.tag);
      el.textContent = item.tag === 'li' ? '· ' + item.text : item.text;
      if (item.tag === 'h2') {{
        el.style.cssText = 'font-size: 23px; line-height: 1.3; margin: 32px 0 12px; font-weight: 600;';
      }} else if (item.tag === 'h3') {{
        el.style.cssText = 'font-size: 19px; line-height: 1.35; margin: 24px 0 10px; font-weight: 600;';
      }} else if (item.tag === 'blockquote') {{
        el.style.cssText = `font-size: 17px; line-height: 1.65; color: {muted}; border-left: 2px solid {accent}; padding-left: 18px; margin: 20px 0;`;
      }} else {{
        el.style.cssText = 'font-size: 18px; line-height: 1.65; margin: 0 0 18px;';
      }}
      article.appendChild(el);
    }}
  }}

  overlay.appendChild(header);
  overlay.appendChild(article);
  document.documentElement.appendChild(overlay);
  document.documentElement.style.overflow = 'hidden';

  document.getElementById('__sara_distill_close__').onclick = () => {{
    overlay.remove();
    document.documentElement.style.overflow = '';
  }};
  return 'on';
}})();"#
    )
}
