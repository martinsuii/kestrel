/*
 * Kestrel's tiny frontend bridge. Everything that used to be Node/Electron IPC
 * now goes through Tauri commands and one event channel: "kestrel://event".
 */
(() => {
  'use strict';
  const T = window.__TAURI__;
  if (!T) {
    console.error('Tauri global API missing — was withGlobalTauri enabled?');
    return;
  }
  const invoke = T.core.invoke;
  let handler = null;
  const pending = [];

  T.event.listen('kestrel://event', (event) => {
    const payload = event.payload;
    if (handler) {
      try { handler(payload); } catch (err) { console.error('event handler failed', err); }
    } else {
      pending.push(payload);
      if (pending.length > 400) pending.shift();
    }
  }).catch((err) => console.error('event listen failed', err));

  window.kestrel = {
    // config & providers
    getConfig: () => invoke('get_config'),
    saveConfig: (patch) => invoke('save_config', { patch }),
    setKey: (providerId, key) => invoke('set_key', { providerId, key }),
    clearKey: (providerId) => invoke('clear_key', { providerId }),
    listModels: (payload) => invoke('list_models', { providerId: payload.providerId, overrides: payload.overrides || null }),
    testProvider: (payload) => invoke('test_provider', { providerId: payload.providerId, overrides: payload.overrides || null }),
    detectOllama: () => invoke('detect_ollama'),
    openExternal: (url) => invoke('open_external', { url }),

    // session control
    run: (goal) => invoke('session_run', { goal }),
    runDemo: () => invoke('session_demo'),
    stop: () => invoke('session_stop'),
    togglePause: () => invoke('session_toggle_pause'),
    handoffDecision: (decision) => invoke('session_handoff', { decision }),
    reviewDecision: (approved) => invoke('session_review', { approved }),
    answerQuestion: (text) => invoke('session_answer', { text }),
    steerSession: (text) => invoke('session_steer', { text }),
    continueLimit: () => invoke('session_continue'),

    // voice (recorded and transcribed in Rust)
    startRecording: () => invoke('voice_start_recording'),
    stopRecording: () => invoke('voice_stop_recording'),
    cancelRecording: () => invoke('voice_cancel_recording'),

    // window / misc
    resizeConsole: (height) => invoke('console_resize', { height }),
    dockSize: (width, height) => invoke('dock_size', { width, height }),
    setupBegin: () => invoke('setup_begin'),
    introFrame: (progress, targetHeight) => invoke('startup_intro', { progress, targetHeight }),
    introEnd: (targetHeight) => invoke('startup_intro_end', { targetHeight }),
    setupIntro: (progress) => invoke('setup_intro', { progress }),
    setupMorph: (progress, targetHeight) => invoke('setup_morph', { progress, targetHeight }),
    whiteboardState: () => invoke('whiteboard_state'),
    closeWhiteboard: () => invoke('whiteboard_close'),
    quit: () => invoke('app_quit'),
    quitFrame: (progress, startHeight) => invoke('quit_frame', { progress, startHeight }),
    quitNow: () => invoke('app_quit_now'),
    browserCheck: () => invoke('browser_check'),
    browserInstall: () => invoke('browser_install'),
    browserSetupDone: () => invoke('browser_setup_done'),
    browserSetupCancel: () => invoke('browser_setup_cancel'),

    // events from Rust
    onEvent: (callback) => {
      handler = callback;
      if (pending.length) {
        const queued = pending.splice(0);
        for (const payload of queued) {
          try { handler(payload); } catch (err) { console.error('queued event failed', err); }
        }
      }
    }
  };
})();
