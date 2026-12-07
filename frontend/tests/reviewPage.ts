import { mount, flushPromises } from '@vue/test-utils';
import { createMemoryHistory } from 'vue-router';
import App from '../src/App.vue';
import { createReviewRouter } from '../src/router';

export async function mountReviewPage() {
  const open = new WeakSet<HTMLElement>();
  function toggle(element: HTMLElement, shown: boolean): void {
    if (shown) open.add(element);
    else open.delete(element);
    const event = new Event('beforetoggle');
    Object.defineProperty(event, 'newState', { value: shown ? 'open' : 'closed' });
    element.dispatchEvent(event);
  }
  Object.defineProperties(HTMLElement.prototype, {
    togglePopover: {
      configurable: true,
      value(this: HTMLElement) {
        toggle(this, !open.has(this));
      },
    },
    hidePopover: {
      configurable: true,
      value(this: HTMLElement) {
        toggle(this, false);
      },
    },
  });
  const router = createReviewRouter(createMemoryHistory());
  await router.push('/');
  await router.isReady();
  const wrapper = mount(App, { global: { plugins: [router] } });
  for (const button of wrapper.findAll('[popovertarget]')) {
    button.element.addEventListener('click', () => {
      const target = button.attributes('popovertarget');
      (wrapper.get(`#${target}`).element as HTMLElement).togglePopover();
    });
  }
  await flushPromises();
  return wrapper;
}
