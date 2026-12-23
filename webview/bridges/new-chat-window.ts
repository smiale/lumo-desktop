//! "New chat window" and "Refresh" buttons, injected into the hosted Lumo web app so every
//! chat window can spawn another independent chat session or reload itself.

import { logError } from '../shared/logger';
import { tauriInvoke } from '../shared/tauri';

const CONTAINER_ID = 'lumo-window-actions';
const NEW_BUTTON_ID = 'lumo-new-chat-window';
const REFRESH_BUTTON_ID = 'lumo-refresh-window';

const CONTAINER_STYLE = `
  position: fixed;
  bottom: 24px;
  right: 24px;
  z-index: 2147483647;
  display: flex;
  flex-direction: row;
  gap: 8px;
`;

const BUTTON_BASE = `
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 8px 12px;
  background: #1a73e8;
  color: #fff;
  border: none;
  border-radius: 20px;
  font: 500 14px / 20px -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif;
  box-shadow: 0 2px 8px rgba(0,0,0,0.15);
  cursor: pointer;
`;

const REFRESH_BUTTON_STYLE = `
  padding: 8px;
  width: 36px;
  height: 36px;
  border-radius: 50%;
  font-size: 14px;
  line-height: 1;
`;

function ensureButtons() {
  if (document.getElementById(CONTAINER_ID)) return;

  const container = document.createElement('div');
  container.id = CONTAINER_ID;
  container.style.cssText = CONTAINER_STYLE;

  const newButton = document.createElement('button');
  newButton.id = NEW_BUTTON_ID;
  newButton.type = 'button';
  newButton.ariaLabel = 'New chat window';
  newButton.style.cssText = BUTTON_BASE;
  newButton.textContent = '+ New chat window';
  newButton.addEventListener('click', () => {
    void tauriInvoke('create_chat_window').catch((err) =>
      logError('create_chat_window failed', err)
    );
  });

  const refreshButton = document.createElement('button');
  refreshButton.id = REFRESH_BUTTON_ID;
  refreshButton.type = 'button';
  refreshButton.ariaLabel = 'Refresh this window';
  refreshButton.style.cssText = BUTTON_BASE + REFRESH_BUTTON_STYLE;
  refreshButton.title = 'Reload this window (loses unsaved input)';
  refreshButton.textContent = '↻';
  refreshButton.addEventListener('click', () => {
    void location.reload();
  });

  container.appendChild(newButton);
  container.appendChild(refreshButton);
  document.body.appendChild(container);

  // Auto-refresh when the window regains focus so a chat list created in another
  // window shows up without the user having to click the reload button.
  // Reloading loses any unsaved input in this window, so the manual button
  // remains available for users who want to avoid that.
  window.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'visible') {
      void location.reload();
    }
  });
}

// Poll for <body> so we can attach as soon as the hosted page is usable.
(function attach() {
  if (document.body) {
    ensureButtons();
    return;
  }
  const observer = new MutationObserver(() => {
    if (document.body) {
      observer.disconnect();
      ensureButtons();
    }
  });
  observer.observe(document.documentElement, { childList: true });
})();
