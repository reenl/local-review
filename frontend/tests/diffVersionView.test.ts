import { mount } from '@vue/test-utils';
import { describe, expect, it, vi } from 'vitest';
import DiffVersionView from '../src/components/DiffVersionView.vue';
import { DiffVersion, Side } from '../src/gen/review.v1';

const workedExample = {
  number: 7,
  base_ref: 'main',
  head_ref: 'feature',
  base_guess: undefined,
  base_oid: 'base-oid',
  head_oid: 'head-oid',
  merge_base_oid: 'merge-base-oid',
  files: [
    {
      path: 'notes/planning.md',
      hunks: [
        {
          old_start: 1,
          new_start: 1,
          rows: [
            { old_line: 1, new_line: 1, side: Side.HEAD, text: '# Planning' },
            { old_line: 2, side: Side.BASE, text: '- write the diff slice' },
            { new_line: 2, side: Side.HEAD, text: '- write the diff slice and the fixture' },
            { old_line: 3, new_line: 3, side: Side.HEAD, text: '- review it' },
          ],
        },
      ],
      context_gaps: [],
      base_text: '# Planning\n- write the diff slice\n- review it\n',
      head_text: '# Planning\n- write the diff slice and the fixture\n- review it\n',
    },
    {
      path: 'src/message.rs',
      hunks: [
        {
          old_start: 0,
          new_start: 1,
          rows: [
            { new_line: 1, side: Side.HEAD, text: 'pub fn message() -> String {' },
            { new_line: 2, side: Side.HEAD, text: '    String::new()' },
            { new_line: 3, side: Side.HEAD, text: '}' },
          ],
        },
      ],
      context_gaps: [],
      base_text: '',
      head_text: 'pub fn message() -> String {\n    String::new()\n}\n',
    },
  ],
};

function acrossTheWire(version: typeof workedExample) {
  return DiffVersion.decode(DiffVersion.encode(DiffVersion.fromPartial(version)).finish());
}

describe('the diff view', () => {
  it('names missing trailing newlines on their own Side without adding code rows', () => {
    const version = DiffVersion.fromPartial({
      ...workedExample,
      files: [
        {
          path: 'last.txt',
          old_path: 'before.txt',
          base_text: 'same',
          head_text: 'same',
          base_no_newline: true,
          head_no_newline: true,
        },
      ],
    });
    const page = mount(DiffVersionView, { props: { version } });
    expect(page.get('.file-body').text()).toContain('Base has no trailing newline.');
    expect(page.get('.file-body').text()).toContain('Head has no trailing newline.');
    expect(page.find('.row').exists()).toBe(false);
    page.unmount();
  });
  it('names a binary file without rendering bytes or Line comment controls', () => {
    const version = DiffVersion.fromPartial({
      ...workedExample,
      files: [{ path: 'image.bin', binary: true, base_mode: 0, head_mode: 0o100644 }],
    });
    const page = mount(DiffVersionView, { props: { version } });
    expect(page.get('.file-header').text()).toContain('Added');
    expect(page.get('.file-body').text()).toBe('Binary file.');
    expect(page.find('.row').exists()).toBe(false);
    expect(page.find('[aria-label^="Write Line comment"]').exists()).toBe(false);
    page.unmount();
  });

  it.each([
    ['Added', 0, 0o100644, undefined],
    ['Deleted', 0o100644, 0, undefined],
    ['Renamed', 0o100644, 0o100644, 'before.txt'],
  ])(
    'shows an empty %s file without inventing code rows',
    (label, base_mode, head_mode, old_path) => {
      const version = DiffVersion.fromPartial({
        ...workedExample,
        files: [{ path: 'empty.txt', old_path, base_mode, head_mode }],
      });
      const page = mount(DiffVersionView, { props: { version } });
      expect(page.get('.file-header').text()).toContain(label);
      if (old_path) expect(page.get('.file-header').text()).toContain('before.txt → empty.txt');
      expect(page.get('.file-body').text()).toBe('Empty file.');
      expect(page.find('.row').exists()).toBe(false);
      page.unmount();
    },
  );

  it('shows a mode-only change with octal modes and no changed rows', () => {
    const version = DiffVersion.fromPartial({
      ...workedExample,
      files: [
        {
          path: 'run',
          base_text: 'run\n',
          head_text: 'run\n',
          base_mode: 0o100644,
          head_mode: 0o100755,
        },
      ],
    });
    const page = mount(DiffVersionView, { props: { version } });
    expect(page.get('.file-body').text()).toContain('Mode changed: 100644 → 100755');
    expect(page.get('.file-body').text()).toContain('No text changes.');
    expect(page.find('.row').exists()).toBe(false);
    page.unmount();
  });

  it.each(['mode', 'binary content'] as const)(
    'clears Reviewed when only %s changes',
    async (change) => {
      const version = DiffVersion.fromPartial({
        ...workedExample,
        files: [
          {
            path: 'file',
            binary: change === 'binary content',
            base_mode: 0o100644,
            head_mode: 0o100644,
            base_blob_oid: 'base',
            head_blob_oid: 'head',
          },
        ],
      });
      const page = mount(DiffVersionView, { props: { version } });
      await page.get('.file input').setValue(true);
      const next = DiffVersion.fromPartial(version);
      next.number++;
      const file = next.files[0];
      if (!file) throw new Error('Expected the file');
      if (change === 'mode') file.head_mode = 0o100755;
      else file.head_blob_oid = 'new binary content';
      await page.setProps({ version: next });
      expect((page.get('.file input').element as HTMLInputElement).checked).toBe(false);
      expect(page.get('.file-body').isVisible()).toBe(true);
      page.unmount();
    },
  );
  it('expands skipped context using the coordinates supplied by Rust in either layout', async () => {
    const version = acrossTheWire(workedExample);
    const file = version.files[0];
    if (!file) throw new Error('Expected a file');
    const context = Array.from({ length: 45 }, (_, index) => ({
      old_line: index + 10,
      new_line: index + 20,
      side: Side.HEAD,
      text: `context ${index}`,
    }));
    file.context_gaps = [{ before_hunk: 0, rows: context }];
    const page = mount(DiffVersionView, { props: { version }, attachTo: document.body });
    expect(page.find('.split-heading').exists()).toBe(false);
    expect(page.get('.layout-group [aria-label="Side by side"]').attributes('aria-pressed')).toBe(
      'true',
    );
    expect(page.get('.context-gap').text()).toContain('45 hidden lines');
    expect(page.findAll('.context-gap .context-expand')).toHaveLength(2);
    expect(page.findAll('.context-side').map((side) => side.attributes('data-side'))).toEqual([
      'Base',
      'Head',
    ]);
    await page.get('.context-side[data-side="Head"] .context-expand').trigger('click');
    expect(page.get('.context-gap').text()).toContain('25 hidden lines');
    const row = page.get('.row[data-side="Base"][data-old-line="35"]');
    expect(row.get('.text').text()).toBe('context 25');
    await row.get('.line-number').trigger('click');
    expect(page.emitted('selectLine')?.[0]?.[0]).toEqual({
      path: file.path,
      side: Side.BASE,
      start_line: 35,
      end_line: 35,
    });
    await page.get('[data-layout="unified"]').trigger('click');
    expect(page.get('.row[data-old-line="35"]').attributes('data-new-line')).toBe('45');
    expect(page.findAll('.context-gap .context-expand')).toHaveLength(1);
    await page.get('.context-expand').trigger('click');
    expect(page.get('.context-gap').text()).toContain('5 hidden lines');
    await page.get('.context-expand').trigger('click');
    expect(page.find('.context-gap').exists()).toBe(false);
    expect(page.get('.row[data-old-line="10"]').get('.text').text()).toBe('context 0');
    page.unmount();
  });

  it('renders an Outdated Line comment inline at the supplied display Anchor', async () => {
    const anchor = { path: 'notes/planning.md', side: Side.HEAD, start_line: 2, end_line: 2 };
    const page = mount(DiffVersionView, {
      props: {
        version: { ...acrossTheWire(workedExample), number: 8 },
        lineComments: [
          {
            diff_version: 7,
            anchor,
            quoted_text: '- write the diff slice',
            body: 'Keep this behavior.',
            display: { diff_version: 8, anchor, outdated: true },
          },
        ],
      },
    });
    const saved = page.get('.line-comment');
    expect(saved.get('summary').text()).toContain('Comment on line 2');
    expect(saved.get('summary').text()).toContain('Outdated');
    expect(saved.get('.comment-author').text()).toContain('User');
    await saved.get('summary').trigger('click');
    expect((saved.element as HTMLDetailsElement).open).toBe(false);
    await saved.get('summary').trigger('click');
    expect((saved.element as HTMLDetailsElement).open).toBe(true);
    expect(saved.text()).not.toContain('Diff version');
    expect(saved.text()).not.toContain('Head line');
    expect(saved.text()).not.toContain('Saved');
    expect(saved.get('blockquote').text()).toBe('- write the diff slice');
    expect(saved.element.previousElementSibling?.getAttribute('data-new-line')).toBe('2');
    expect(saved.element.previousElementSibling?.getAttribute('data-side')).toBe('Head');
    await page.get('[data-layout="unified"]').trigger('click');
    expect(page.findAll('.line-comment')).toHaveLength(1);
    expect(page.get('.line-comment').text()).toContain('Keep this behavior.');
    page.unmount();
  });

  it('opens short skipped gaps without a separator', () => {
    const version = acrossTheWire(workedExample);
    const file = version.files[0];
    if (!file) throw new Error('Expected a file');
    file.context_gaps = [
      {
        before_hunk: 1,
        rows: [{ old_line: 30, new_line: 40, side: Side.HEAD, text: 'trailing context' }],
      },
    ];
    const page = mount(DiffVersionView, { props: { version } });
    expect(page.find('.context-gap').exists()).toBe(false);
    expect(page.get('.row[data-side="Head"][data-new-line="40"]').get('.text').text()).toBe(
      'trailing context',
    );
    page.unmount();
  });

  it('collapses reviewed files independently and keeps the checkmark when reopened', async () => {
    const page = mount(DiffVersionView, {
      props: { version: acrossTheWire(workedExample) },
      attachTo: document.body,
    });
    const files = page.findAll('.file');
    const first = files[0];
    const second = files[1];
    if (!first || !second) throw new Error('Expected two changed files');
    const body = first.get('.file-body').element;
    await first.get('input[type="checkbox"]').setValue(true);
    expect(first.get('.file-body').isVisible()).toBe(false);
    expect(second.get('.file-body').isVisible()).toBe(true);
    expect(first.get('.file-toggle').attributes('aria-expanded')).toBe('false');
    await first.get('.file-toggle').trigger('click');
    expect(first.get('.file-body').isVisible()).toBe(true);
    expect(first.get('.file-body').element).toBe(body);
    expect((first.get('input').element as HTMLInputElement).checked).toBe(true);
    await page.get('[data-layout="unified"]').trigger('click');
    expect((first.get('input').element as HTMLInputElement).checked).toBe(true);
    await first.get('.file-toggle').trigger('click');
    await first.get('input').setValue(false);
    expect(first.get('.file-body').isVisible()).toBe(true);
    expect(first.get('.file-toggle').attributes('aria-expanded')).toBe('true');
    page.unmount();
  });

  it('keeps an unchanged reviewed file open after navigation and a newer Diff version', async () => {
    const page = mount(DiffVersionView, {
      props: { version: acrossTheWire(workedExample) },
      attachTo: document.body,
    });
    const first = page.get('.file');
    const scrollIntoView = vi.fn();
    Object.defineProperty(first.element, 'scrollIntoView', { value: scrollIntoView });
    await first.get('input').setValue(true);
    await page.get('.files button').trigger('click');
    expect(first.get('.file-body').isVisible()).toBe(true);
    expect((first.get('input').element as HTMLInputElement).checked).toBe(true);
    expect(scrollIntoView).toHaveBeenCalledWith({ block: 'start' });
    await page.setProps({ version: { ...acrossTheWire(workedExample), number: 8 } });
    expect((first.get('input').element as HTMLInputElement).checked).toBe(true);
    expect(first.get('.file-body').isVisible()).toBe(true);
    page.unmount();
  });

  it('keeps unchanged reviewed files collapsed and reopens only changed files', async () => {
    const page = mount(DiffVersionView, {
      props: { version: acrossTheWire(workedExample) },
      attachTo: document.body,
    });
    const unchanged = page.get('[data-file="notes/planning.md"].file');
    const changed = page.get('[data-file="src/message.rs"].file');
    await unchanged.get('input[type="checkbox"]').setValue(true);
    await changed.get('input[type="checkbox"]').setValue(true);
    const next = acrossTheWire(workedExample);
    next.number = 8;
    next.head_oid = 'new-head-oid';
    const file = next.files.find((file) => file.path === 'src/message.rs');
    if (!file) throw new Error('Expected the changed file');
    file.head_text = 'pub fn message() -> String {\n    "updated".to_owned()\n}\n';
    const row = file.hunks[0]?.rows.find((row) => row.new_line === 2);
    if (!row) throw new Error('Expected the changed row');
    row.text = '    "updated".to_owned()';
    await page.setProps({ version: next });
    expect((unchanged.get('input').element as HTMLInputElement).checked).toBe(true);
    expect(unchanged.get('.file-body').isVisible()).toBe(false);
    expect((changed.get('input').element as HTMLInputElement).checked).toBe(false);
    expect(changed.get('.file-body').isVisible()).toBe(true);
    page.unmount();
  });

  it.each(['Base', 'rename'] as const)(
    'clears Reviewed when the %s changes without a Head edit',
    async (change) => {
      const page = mount(DiffVersionView, {
        props: { version: acrossTheWire(workedExample) },
        attachTo: document.body,
      });
      const file = page.get('[data-file="notes/planning.md"].file');
      await file.get('input').setValue(true);
      const next = acrossTheWire(workedExample);
      next.number = 8;
      const planning = next.files.find((file) => file.path === 'notes/planning.md');
      if (!planning) throw new Error('Expected the planning file');
      if (change === 'Base') {
        planning.base_text = '# Planning\n- write the previous diff slice\n- review it\n';
        const removed = planning.hunks[0]?.rows.find((row) => row.old_line === 2);
        if (!removed) throw new Error('Expected the Base row');
        removed.text = '- write the previous diff slice';
      } else planning.old_path = 'notes/previous-planning.md';
      await page.setProps({ version: next });
      expect((file.get('input').element as HTMLInputElement).checked).toBe(false);
      expect(file.get('.file-body').isVisible()).toBe(true);
      page.unmount();
    },
  );

  it('does not restore Reviewed when a removed file returns in a later Diff version', async () => {
    const page = mount(DiffVersionView, {
      props: { version: acrossTheWire(workedExample) },
      attachTo: document.body,
    });
    await page.get('[data-file="notes/planning.md"].file input').setValue(true);
    const removed = acrossTheWire(workedExample);
    removed.number = 8;
    removed.files = removed.files.filter((file) => file.path !== 'notes/planning.md');
    await page.setProps({ version: removed });
    expect(page.find('[data-file="notes/planning.md"].file').exists()).toBe(false);
    await page.setProps({ version: { ...acrossTheWire(workedExample), number: 9 } });
    const restored = page.get('[data-file="notes/planning.md"].file');
    expect((restored.get('input').element as HTMLInputElement).checked).toBe(false);
    expect(restored.get('.file-body').isVisible()).toBe(true);
    page.unmount();
  });

  const wrapper = mount(DiffVersionView, { props: { version: acrossTheWire(workedExample) } });

  it.each([
    ['Base', '# Planning\n- write the diff slice'],
    ['Head', '# Planning\n- write the diff slice and the fixture'],
  ])('copies only %s code when a selection crosses adjacent rows', async (side, expected) => {
    const page = mount(DiffVersionView, {
      props: { version: acrossTheWire(workedExample) },
      attachTo: document.body,
    });
    const lines = page.get('.file').findAll(`.row[data-side="${side}"] .text`);
    const first = lines[0]?.element;
    const last = lines[1]?.element;
    if (!first || !last) throw new Error('Expected two selectable code lines');
    await lines[0]?.trigger('pointerdown', { button: 0 });
    const range = document.createRange();
    range.setStart(first, 0);
    range.setEnd(last, last.childNodes.length);
    const selection = window.getSelection();
    selection?.removeAllRanges();
    selection?.addRange(range);
    const setData = vi.fn();
    const event = new Event('copy', { bubbles: true, cancelable: true });
    Object.defineProperty(event, 'clipboardData', { value: { setData } });
    first.dispatchEvent(event);
    expect(setData).toHaveBeenCalledWith('text/plain', expected);
    expect(event.defaultPrevented).toBe(true);
    selection?.removeAllRanges();
    page.unmount();
  });

  it('colors source syntax while retaining the original code text', () => {
    const page = mount(DiffVersionView, { props: { version: acrossTheWire(workedExample) } });
    const rust = page.get('.file[data-file="src/message.rs"]');
    expect(rust.get('.hljs-keyword').text()).toBe('pub');
    expect(rust.findAll('.text').map((line) => line.element.textContent)).toEqual([
      'pub fn message() -> String {',
      '    String::new()',
      '}',
    ]);
    page.unmount();
  });

  it.each(['Base', 'Head'])(
    'keeps the original Side when Shift+click extends toward %s',
    async (side) => {
      const page = mount(DiffVersionView, {
        props: { version: acrossTheWire(workedExample) },
        attachTo: document.body,
      });
      const first = page.get('.row[data-side="Base"] .text');
      await first.trigger('pointerdown', { button: 0 });
      const range = document.createRange();
      range.selectNodeContents(first.element);
      const selection = window.getSelection();
      selection?.removeAllRanges();
      selection?.addRange(range);
      const anchor = selection?.anchorNode;
      await first.trigger('pointerup', { button: 0 });
      await page
        .get(`.row[data-side="${side}"] .text`)
        .trigger('pointerdown', { button: 0, shiftKey: true });
      expect(page.get('.diff-version').attributes('data-selection-side')).toBe('Base');
      expect(selection?.rangeCount).toBe(1);
      expect(selection?.anchorNode).toBe(anchor);
      selection?.removeAllRanges();
      page.unmount();
    },
  );

  it('keeps multiline token colors and escapes source markup', () => {
    const source = '/* start\nmiddle\n*/\nconst TEXT: &str = "<img src=x onerror=alert(1)>";\n';
    const version = {
      ...workedExample,
      files: [
        {
          path: 'example.rs',
          context_gaps: [],
          base_text: source,
          head_text: source,
          hunks: [
            {
              old_start: 2,
              new_start: 2,
              rows: [
                { old_line: 2, new_line: 2, side: Side.HEAD, text: 'middle' },
                {
                  old_line: 4,
                  new_line: 4,
                  side: Side.HEAD,
                  text: 'const TEXT: &str = "<img src=x onerror=alert(1)>";',
                },
              ],
            },
          ],
        },
      ],
    };
    const page = mount(DiffVersionView, { props: { version: acrossTheWire(version) } });
    expect(page.findAll('.hljs-comment').map((token) => token.text())).toEqual([
      'middle',
      'middle',
    ]);
    expect(page.find('img').exists()).toBe(false);
    expect(page.get('.hljs-string').text()).toBe('"<img src=x onerror=alert(1)>"');
    page.unmount();
  });

  it('starts with Base and Head side by side, aligning changes between context lines', () => {
    expect(wrapper.get('[data-layout="split"]').attributes('aria-pressed')).toBe('true');
    const pairs = wrapper.get('.file').findAll('.split-pair');
    expect(pairs).toHaveLength(3);
    expect(pairs[0]?.findAll('.text').map((item) => item.text())).toEqual([
      '# Planning',
      '# Planning',
    ]);
    expect(pairs[1]?.get('[data-side="Base"] .text').text()).toBe('- write the diff slice');
    expect(pairs[1]?.get('[data-side="Head"] .text').text()).toBe(
      '- write the diff slice and the fixture',
    );
    expect(wrapper.findAll('.file')[1]?.findAll('.split-pair')).toHaveLength(3);
    expect(wrapper.findAll('.file')[1]?.findAll('[data-side="Base"]')).toHaveLength(0);
  });

  it('pads unequal changes without shifting the next context row', () => {
    const version = {
      ...workedExample,
      files: [
        {
          path: 'changed.rs',
          context_gaps: [],
          base_text: '',
          head_text: '',
          hunks: [
            {
              old_start: 9,
              new_start: 19,
              rows: [
                { old_line: 9, new_line: 19, side: Side.HEAD, text: 'before' },
                { old_line: 10, side: Side.BASE, text: 'removed' },
                { new_line: 20, side: Side.HEAD, text: 'added one' },
                { new_line: 21, side: Side.HEAD, text: 'added two' },
                { new_line: 22, side: Side.HEAD, text: 'added three' },
                { old_line: 11, new_line: 23, side: Side.HEAD, text: 'after' },
              ],
            },
          ],
        },
      ],
    };
    const page = mount(DiffVersionView, { props: { version: acrossTheWire(version) } });
    expect(
      page.findAll('.split-pair').map((pair) => pair.findAll('.text').map((text) => text.text())),
    ).toEqual([
      ['before', 'before'],
      ['removed', 'added one'],
      ['added two'],
      ['added three'],
      ['after', 'after'],
    ]);
    page.unmount();
  });

  it('keeps context Line comments and selection on their own Side in both layouts', async () => {
    const baseAnchor = { path: 'changed.rs', side: Side.BASE, start_line: 4, end_line: 4 };
    const headAnchor = { path: 'changed.rs', side: Side.HEAD, start_line: 9, end_line: 9 };
    const version = {
      ...workedExample,
      files: [
        {
          path: 'changed.rs',
          context_gaps: [],
          base_text: '',
          head_text: '',
          hunks: [
            {
              old_start: 4,
              new_start: 9,
              rows: [{ old_line: 4, new_line: 9, side: Side.HEAD, text: 'context' }],
            },
          ],
        },
      ],
    };
    const page = mount(DiffVersionView, {
      props: {
        version: acrossTheWire(version),
        selectedAnchor: baseAnchor,
        lineComments: [
          {
            diff_version: 7,
            anchor: baseAnchor,
            body: 'On Base.',
            quoted_text: 'context',
            display: undefined,
          },
          {
            diff_version: 7,
            anchor: headAnchor,
            body: 'On Head.',
            quoted_text: 'context',
            display: undefined,
          },
        ],
      },
      slots: { editor: '<textarea aria-label="Line comment draft">Draft</textarea>' },
    });
    const cells = page.findAll('.split-cell');
    expect(cells[0]?.get('.line-comment').text()).toContain('On Base.');
    expect(cells[1]?.get('.line-comment').text()).toContain('On Head.');
    expect(page.findAll('.line-comment')).toHaveLength(2);
    expect(cells[0]?.find('.inline-editor').exists()).toBe(true);
    expect(cells[1]?.find('.inline-editor').exists()).toBe(false);
    await page
      .get('[aria-label="Write Line comment on Head line 9 in changed.rs"]')
      .trigger('click');
    expect(page.emitted('selectLine')).toEqual([[headAnchor]]);
    await page.get('[data-layout="unified"]').trigger('click');
    expect(page.findAll('.line-comment')).toHaveLength(2);
    expect(page.findAll('.inline-editor')).toHaveLength(1);
    page.unmount();
  });

  it('groups the changed files into folders beside their contents', () => {
    const listed = wrapper.findAll('.files button');
    expect(listed.map((item) => item.attributes('title'))).toEqual([
      'notes/planning.md',
      'src/message.rs',
    ]);

    const sections = wrapper.findAll('section.file');
    expect(sections).toHaveLength(2);
    expect(wrapper.findAll('.files summary').map((item) => item.attributes('title'))).toEqual([
      'notes',
      'src',
    ]);
    expect(wrapper.get('.files button').text()).toBe('planning.md');
  });

  it('filters the file tree without removing any code from the diff', async () => {
    const page = mount(DiffVersionView, {
      props: { version: acrossTheWire(workedExample) },
      attachTo: document.body,
    });
    await page.get('input[type="search"]').setValue('SRC/MESSAGE');
    expect(page.findAll('.file-tree button').map((item) => item.text())).toEqual(['message.rs']);
    expect(page.findAll('.file')).toHaveLength(2);
    await page.get('input').setValue('does-not-exist');
    expect(page.get('.files').text()).toContain('No matching files.');
    await page.get('[aria-label="Clear file filter"]').trigger('click');
    expect((page.get('input').element as HTMLInputElement).value).toBe('');
    expect(document.activeElement).toBe(page.get('input').element);
    expect(page.find('[aria-label="Clear file filter"]').exists()).toBe(false);
    expect(page.findAll('.file-tree button')).toHaveLength(2);
    page.unmount();
  });

  it.each([
    ['config', 'config/app.toml'],
    ['config/app.toml', 'config'],
  ])('keeps both files reachable when %s and %s share a folder path', (first, second) => {
    const version = {
      ...workedExample,
      files: [first, second].map((path) => ({
        path,
        hunks: [],
        context_gaps: [],
        base_text: '',
        head_text: '',
      })),
    };
    const page = mount(DiffVersionView, { props: { version: acrossTheWire(version) } });
    expect(page.findAll('.files button').map((item) => item.attributes('title'))).toEqual([
      'config/app.toml',
      'config',
    ]);
    page.unmount();
  });

  it('draws each file hunks in file order', () => {
    const hunks = wrapper.findAll('section.file:first-of-type .hunk');
    expect(hunks.length).toBeGreaterThanOrEqual(1);
    const anchors = wrapper.findAll('.hunk').map((hunk) => ({
      file: hunk.attributes('data-file'),
      oldStart: hunk.attributes('data-old-start'),
      newStart: hunk.attributes('data-new-start'),
    }));
    expect(anchors).toEqual([
      { file: 'notes/planning.md', oldStart: '1', newStart: '1' },
      { file: 'src/message.rs', oldStart: '0', newStart: '1' },
    ]);
  });

  it('can switch to Unified with old_line, new_line and Side on every row', async () => {
    const page = mount(DiffVersionView, { props: { version: acrossTheWire(workedExample) } });
    await page.get('[data-layout="unified"]').trigger('click');
    expect(page.find('.split-pair').exists()).toBe(false);
    const rows = page.findAll('.row').map((row) => ({
      oldLine: row.attributes('data-old-line'),
      newLine: row.attributes('data-new-line'),
      side: row.attributes('data-side'),
      text: row.get('.text').element.textContent ?? '',
    }));
    expect(rows).toEqual([
      { oldLine: '1', newLine: '1', side: 'Head', text: '# Planning' },
      { oldLine: '2', newLine: '', side: 'Base', text: '- write the diff slice' },
      {
        oldLine: '',
        newLine: '2',
        side: 'Head',
        text: '- write the diff slice and the fixture',
      },
      { oldLine: '3', newLine: '3', side: 'Head', text: '- review it' },
      {
        oldLine: '',
        newLine: '1',
        side: 'Head',
        text: 'pub fn message() -> String {',
      },
      { oldLine: '', newLine: '2', side: 'Head', text: '    String::new()' },
      { oldLine: '', newLine: '3', side: 'Head', text: '}' },
    ]);
    page.unmount();
  });

  it('leaves the anchor coordinates reachable in the DOM', () => {
    const anchor = wrapper.find(
      '[data-file="notes/planning.md"][data-side="Base"][data-old-line="2"]',
    );
    expect(anchor.exists()).toBe(true);
    expect(anchor.attributes('data-new-line')).toBe('');
  });
});
