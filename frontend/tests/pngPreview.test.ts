import { mount } from '@vue/test-utils';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import DiffVersionView from '../src/components/DiffVersionView.vue';
import { DiffVersion } from '../src/gen/review.v1';

const createObjectURL = vi.fn<(blob: Blob) => string>(() => 'blob:png-preview');
const revokeObjectURL = vi.fn();

beforeEach(() => {
  createObjectURL.mockClear();
  revokeObjectURL.mockClear();
  vi.stubGlobal(
    'URL',
    class extends URL {
      static createObjectURL = createObjectURL;
      static revokeObjectURL = revokeObjectURL;
    },
  );
});

afterEach(() => vi.unstubAllGlobals());

it.each(['Base', 'Head'] as const)(
  'keeps the other Side visible when only %s has a preview',
  (side) => {
    const png = Uint8Array.from([137, 80, 78, 71]);
    const version = DiffVersion.fromPartial({
      number: 1,
      files: [
        {
          path: 'image.png',
          binary: true,
          base_mode: 0o100644,
          head_mode: 0o100644,
          base_png: side === 'Base' ? png : new Uint8Array(),
          head_png: side === 'Head' ? png : new Uint8Array(),
        },
      ],
    });
    const page = mount(DiffVersionView, { props: { version } });
    const previews = page.findAll('.image-preview');
    expect(previews.map((preview) => preview.get('figcaption').text())).toEqual(['Base', 'Head']);
    expect(page.findAll('img')).toHaveLength(1);
    expect(page.get('img').attributes('alt')).toBe(`${side}: image.png`);
    expect(page.get('.image-preview .no-hunks').text()).toContain('Image preview unavailable.');
    page.unmount();
    expect(revokeObjectURL).toHaveBeenCalledTimes(1);
  },
);

it('falls back to a clear message when the image cannot be decoded', async () => {
  const version = DiffVersion.fromPartial({
    number: 1,
    files: [{ path: 'broken.png', binary: true, head_png: Uint8Array.from([137, 80, 78, 71]) }],
  });
  const page = mount(DiffVersionView, { props: { version } });
  await page.get('img').trigger('error');
  expect(page.get('.image-preview').text()).toContain('Image preview unavailable.');
  expect(page.find('img').exists()).toBe(false);
  page.unmount();
});

it('releases the previous image when the human accepts a newer Diff version', async () => {
  const version = DiffVersion.fromPartial({
    number: 1,
    files: [{ path: 'image.png', binary: true, head_png: Uint8Array.from([137, 80, 78, 71]) }],
  });
  createObjectURL.mockReturnValueOnce('blob:first').mockReturnValueOnce('blob:second');
  const page = mount(DiffVersionView, { props: { version } });
  expect(page.get('img').attributes('src')).toBe('blob:first');
  const next = DiffVersion.fromPartial(version);
  next.number = 2;
  const image = next.files[0];
  if (!image) throw new Error('Expected the image');
  image.head_png = Uint8Array.from([137, 80, 78, 71, 1]);
  await page.setProps({ version: next });
  expect(page.get('img').attributes('src')).toBe('blob:second');
  expect(revokeObjectURL).toHaveBeenCalledWith('blob:first');
  page.unmount();
  expect(revokeObjectURL).toHaveBeenCalledWith('blob:second');
});

it.each([
  ['added', [], [137, 80, 78, 71], ['Head']],
  ['deleted', [137, 80, 78, 71], [], ['Base']],
  ['modified', [137, 80, 78, 71], [137, 80, 78, 71, 1], ['Base', 'Head']],
] as const)(
  'previews the %s PNG on its own Side without Line comment controls',
  (_, base, head, sides) => {
    const version = DiffVersion.fromPartial({
      number: 1,
      files: [
        {
          path: 'image.png',
          binary: true,
          base_mode: base.length ? 0o100644 : 0,
          head_mode: head.length ? 0o100644 : 0,
          base_png: Uint8Array.from(base),
          head_png: Uint8Array.from(head),
        },
      ],
    });
    const page = mount(DiffVersionView, {
      props: { version: DiffVersion.decode(DiffVersion.encode(version).finish()) },
    });
    expect(page.findAll('.image-preview figcaption').map((caption) => caption.text())).toEqual(
      sides.length === 2 ? sides : [],
    );
    expect(page.findAll('img').map((img) => img.attributes('alt'))).toEqual(
      sides.map((side) => `${side}: image.png`),
    );
    expect(page.get('img').attributes('src')).toBe('blob:png-preview');
    expect(createObjectURL.mock.calls[0]?.[0]).toBeInstanceOf(Blob);
    expect(page.find('.row').exists()).toBe(false);
    expect(page.find('[aria-label^="Write Line comment"]').exists()).toBe(false);
    page.unmount();
    expect(revokeObjectURL).toHaveBeenCalledTimes(sides.length);
  },
);
