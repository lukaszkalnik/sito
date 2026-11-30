import { renderHook } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import { useShortcuts } from './useShortcuts';

function press(key: string, repeat = false, init: KeyboardEventInit = {}): KeyboardEvent {
  const event = new KeyboardEvent('keydown', { key, repeat, cancelable: true, ...init });
  window.dispatchEvent(event);
  return event;
}

describe('useShortcuts', () => {
  it('runs the handler of the pressed key and claims the key', () => {
    const reject = vi.fn();
    renderHook(() => useShortcuts({ reject }));

    expect(press('Delete').defaultPrevented).toBe(true);
    expect(reject).toHaveBeenCalledOnce();
  });

  it('rejects with ⌫ and ⌘⌫ as with Delete', () => {
    const reject = vi.fn();
    renderHook(() => useShortcuts({ reject }));

    expect(press('Backspace').defaultPrevented).toBe(true);
    expect(press('Backspace', false, { metaKey: true }).defaultPrevented).toBe(true);
    expect(reject).toHaveBeenCalledTimes(2);
  });

  it('rejects once per press, not again while ⌫ is held', () => {
    const reject = vi.fn();
    renderHook(() => useShortcuts({ reject }));

    press('Backspace');
    press('Backspace', true);
    press('Backspace', true);

    expect(reject).toHaveBeenCalledOnce();
  });

  it('leaves keys of unavailable or unknown actions to the browser', () => {
    renderHook(() => useShortcuts({ previous: null }));

    expect(press('ArrowLeft').defaultPrevented).toBe(false);
    expect(press('a').defaultPrevented).toBe(false);
  });

  it('uses the latest handlers and stops listening on unmount', () => {
    const first = vi.fn();
    const second = vi.fn();
    const { rerender, unmount } = renderHook(({ close }) => useShortcuts({ close }), {
      initialProps: { close: first },
    });
    rerender({ close: second });
    press('Escape');
    unmount();
    press('Escape');

    expect(first).not.toHaveBeenCalled();
    expect(second).toHaveBeenCalledOnce();
  });

  it('rejects once per press, not again while Delete is held', () => {
    const reject = vi.fn();
    renderHook(() => useShortcuts({ reject }));

    press('Delete');
    const repeated = press('Delete', true);
    press('Delete', true);

    expect(reject).toHaveBeenCalledOnce();
    // The held key is still claimed, so the browser does nothing with it either.
    expect(repeated.defaultPrevented).toBe(true);
  });

  it('keeps stepping while an arrow key is held', () => {
    const next = vi.fn();
    renderHook(() => useShortcuts({ next }));

    press('ArrowRight');
    press('ArrowRight', true);
    press('ArrowRight', true);

    expect(next).toHaveBeenCalledTimes(3);
  });

  it('leaves only the keys of an open modal layer acting', () => {
    const closeWindow = vi.fn();
    const next = vi.fn();
    const closeMenu = vi.fn();
    renderHook(() => useShortcuts({ close: closeWindow, next }));
    const menu = renderHook(
      ({ open }) => useShortcuts({ close: open ? closeMenu : null }, 'modal'),
      {
        initialProps: { open: true },
      },
    );

    press('Escape');
    const stepped = press('ArrowRight');

    expect(closeMenu).toHaveBeenCalledOnce();
    expect(closeWindow).not.toHaveBeenCalled();
    expect(next).not.toHaveBeenCalled();
    expect(stepped.defaultPrevented).toBe(false);

    // A closed menu, or one unmounted, leaves the page's keys acting again.
    menu.rerender({ open: false });
    press('Escape');
    expect(closeWindow).toHaveBeenCalledOnce();
    menu.rerender({ open: true });
    menu.unmount();
    press('ArrowRight');
    expect(next).toHaveBeenCalledOnce();
  });

  it('does not close the window with the Escape that closed a menu mounted first', () => {
    // A menu inside the window mounts, and so listens, before the window's
    // own keys. In the real app React applies the menu's closing between the
    // two listeners (a microtask checkpoint), so the modal layer is already
    // gone when the window's listener sees the same Escape.
    const closeWindow = vi.fn();
    const menu = renderHook(
      ({ open }) =>
        useShortcuts({ close: open ? () => menu.rerender({ open: false }) : null }, 'modal'),
      { initialProps: { open: true } },
    );
    renderHook(() => useShortcuts({ close: closeWindow }));

    press('Escape');
    expect(closeWindow).not.toHaveBeenCalled();

    press('Escape');
    expect(closeWindow).toHaveBeenCalledOnce();
  });
});
