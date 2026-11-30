import '@bookeeper/ui/fonts.css';
import '@bookeeper/ui/tokens.css';
import '@bookeeper/ui/base.css';
import './app/global.css';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './app';
import { BridgeProvider, createMockBridge, isTauri, scenarioFromHash, tauriBridge, type Bridge } from './bridge';
import { LocaleProvider } from './shell';

/** Outside Tauri: `#scenario=<name>` picks the data and the first route (`list` without one). */
function previewBridge(): Bridge {
  const hash = window.location.hash;
  const scenario = scenarioFromHash(/scenario=/.test(hash) ? hash : '#scenario=list');
  // The hash router reads the same hash: it opens on the scenario's route.
  window.history.replaceState(null, '', `#${scenario.route}`);
  return createMockBridge(scenario.data, { delayMs: 150, forcedTheme: scenario.theme });
}

const bridge = isTauri() ? tauriBridge() : previewBridge();

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <LocaleProvider>
      <BridgeProvider bridge={bridge}>
        <App />
      </BridgeProvider>
    </LocaleProvider>
  </StrictMode>,
);
