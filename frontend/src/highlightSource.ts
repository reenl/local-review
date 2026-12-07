import hljs from 'highlight.js/lib/common';

const languages: Record<string, string> = {
  js: 'javascript',
  jsx: 'javascript',
  mjs: 'javascript',
  cjs: 'javascript',
  ts: 'typescript',
  tsx: 'typescript',
  vue: 'xml',
  html: 'xml',
  svg: 'xml',
  xml: 'xml',
  css: 'css',
  scss: 'scss',
  json: 'json',
  md: 'markdown',
  rs: 'rust',
  py: 'python',
  rb: 'ruby',
  go: 'go',
  java: 'java',
  c: 'c',
  h: 'c',
  cpp: 'cpp',
  sh: 'bash',
  bash: 'bash',
  yml: 'yaml',
  yaml: 'yaml',
  sql: 'sql',
  toml: 'ini',
  ini: 'ini',
};

export function highlightSource(
  path: string,
  source: string,
): { text: string; html: string }[] | undefined {
  const language = languages[path.split('.').pop()?.toLowerCase() ?? ''];
  if (language === undefined || !hljs.getLanguage(language)) return undefined;
  const html = hljs.highlight(source, { language, ignoreIllegals: true }).value;
  const raw = source.split('\n');
  const open: string[] = [];
  return html.split('\n').map((line, index) => {
    const prefix = open.join('');
    for (const [tag] of line.matchAll(/<span\b[^>]*>|<\/span>/g)) {
      if (tag === '</span>') open.pop();
      else open.push(tag);
    }
    return { text: raw[index] ?? '', html: prefix + line + '</span>'.repeat(open.length) };
  });
}
