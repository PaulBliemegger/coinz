export const modifier = /Mac|iPhone|iPad|iPod/.test(navigator.platform) ? 'Cmd' : 'Ctrl';

// A touch-first device can also have a hardware keyboard. A virtual keyboard
// commonly sends composition events or keys without a physical code.
export function revealKeyboardHints() {
  function detect(event: KeyboardEvent) {
    if (event.isComposing || !event.code || event.code === 'Unidentified') return;
    if (event.key === 'Enter' && !event.ctrlKey && !event.metaKey && !event.shiftKey) return;
    document.documentElement.dataset.keyboard = '';
    window.removeEventListener('keydown', detect, true);
  }
  window.addEventListener('keydown', detect, true);
  return () => window.removeEventListener('keydown', detect, true);
}
