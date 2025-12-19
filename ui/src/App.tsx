import { useState, useEffect, useRef, useCallback } from "react";
import useBrowserStore from "./store/browser";
import "./App.css";

const BASE_URL = import.meta.env.BASE_URL || "";

function App() {
  const {
    navigation,
    navigate,
    goBack,
    goForward,
    reload,
    goHome,
    setLoading,
    setCurrentTitle,
    bookmarks,
    loadBookmarks,
    addBookmark,
    removeBookmark,
    isBookmarked,
    historyEntries,
    loadHistory,
    settings,
    loadSettings,
    updateSettings,
    spiderDrawerOpen,
    setSpiderDrawerOpen,
    spiderMessages,
    spiderContextEnabled,
    setSpiderContextEnabled,
    sendSpiderChat,
    clearSpiderChat,
  } = useBrowserStore();

  const [urlInput, setUrlInput] = useState("");
  const [spiderInput, setSpiderInput] = useState("");
  const [showBookmarks, setShowBookmarks] = useState(false);
  const [showHistory, setShowHistory] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [selectedText, setSelectedText] = useState("");
  const iframeRef = useRef<HTMLIFrameElement>(null);
  const spiderMessagesEndRef = useRef<HTMLDivElement>(null);

  // Load data on mount
  useEffect(() => {
    loadBookmarks();
    loadHistory();
    loadSettings();
  }, []);

  // Update URL input when navigation changes
  useEffect(() => {
    setUrlInput(navigation.currentUrl || "");
  }, [navigation.currentUrl]);

  // Scroll spider messages to bottom
  useEffect(() => {
    if (spiderMessagesEndRef.current) {
      spiderMessagesEndRef.current.scrollIntoView({ behavior: "smooth" });
    }
  }, [spiderMessages]);

  // Listen for messages from iframe (navigation events)
  useEffect(() => {
    const handleMessage = (event: MessageEvent) => {
      if (event.data?.type === 'navigate') {
        navigate(event.data.url);
      }
    };

    window.addEventListener('message', handleMessage);
    return () => window.removeEventListener('message', handleMessage);
  }, [navigate]);

  // Handle text selection in iframe
  useEffect(() => {
    const handleSelectionChange = () => {
      try {
        const selection = iframeRef.current?.contentWindow?.getSelection?.();
        if (selection && selection.toString().trim()) {
          setSelectedText(selection.toString().trim());
        }
      } catch (e) {
        // Cross-origin restrictions prevent access
      }
    };

    const interval = setInterval(handleSelectionChange, 500);
    return () => clearInterval(interval);
  }, []);

  const handleNavigate = useCallback((e: React.FormEvent) => {
    e.preventDefault();
    if (urlInput.trim()) {
      navigate(urlInput.trim());
    }
  }, [urlInput, navigate]);

  const handleIframeLoad = useCallback(() => {
    setLoading(false);
    // Try to get title from iframe
    try {
      const title = iframeRef.current?.contentDocument?.title;
      if (title) {
        setCurrentTitle(title);
      }
    } catch (e) {
      // Cross-origin restrictions
    }
  }, [setLoading, setCurrentTitle]);

  const toggleBookmark = useCallback(async () => {
    if (navigation.currentUrl) {
      if (isBookmarked(navigation.currentUrl)) {
        await removeBookmark(navigation.currentUrl);
      } else {
        await addBookmark(navigation.currentUrl, navigation.currentTitle);
      }
    }
  }, [navigation.currentUrl, navigation.currentTitle, isBookmarked, addBookmark, removeBookmark]);

  const handleSpiderSend = useCallback(async (mode: string = 'chat', selection?: string) => {
    const message = mode === 'chat' ? spiderInput : '';
    if (!message && mode === 'chat') return;

    await sendSpiderChat(
      message || `${mode} this page`,
      mode,
      selection
    );

    if (mode === 'chat') {
      setSpiderInput('');
    }
  }, [spiderInput, sendSpiderChat]);

  const getIframeSrc = () => {
    if (!navigation.currentUrl) return 'about:blank';
    return `${BASE_URL}/p?u=${encodeURIComponent(navigation.currentUrl)}`;
  };

  const canGoBack = navigation.currentIndex > 0;
  const canGoForward = navigation.currentIndex < navigation.history.length - 1;

  return (
    <div className="browser-container">
      {/* Top Bar */}
      <div className="browser-chrome">
        <div className="navigation-buttons">
          <button
            onClick={goBack}
            disabled={!canGoBack}
            title="Back"
            className="nav-button"
          >
            ←
          </button>
          <button
            onClick={goForward}
            disabled={!canGoForward}
            title="Forward"
            className="nav-button"
          >
            →
          </button>
          <button
            onClick={reload}
            title="Reload"
            className="nav-button"
          >
            ↻
          </button>
          <button
            onClick={goHome}
            title="Home"
            className="nav-button"
          >
            ⌂
          </button>
        </div>

        <form onSubmit={handleNavigate} className="url-bar-form">
          <input
            type="text"
            value={urlInput}
            onChange={(e) => setUrlInput(e.target.value)}
            placeholder="Enter URL or search..."
            className="url-input"
          />
          {navigation.loading && <span className="loading-indicator">⏳</span>}
        </form>

        <div className="toolbar-buttons">
          <button
            onClick={toggleBookmark}
            title={isBookmarked(navigation.currentUrl) ? "Remove bookmark" : "Add bookmark"}
            className={`toolbar-button ${isBookmarked(navigation.currentUrl) ? 'active' : ''}`}
          >
            ★
          </button>
          <button
            onClick={() => setShowBookmarks(!showBookmarks)}
            title="Bookmarks"
            className="toolbar-button"
          >
            📚
          </button>
          <button
            onClick={() => setShowHistory(!showHistory)}
            title="History"
            className="toolbar-button"
          >
            🕐
          </button>
          <button
            onClick={() => setShowSettings(!showSettings)}
            title="Settings"
            className="toolbar-button"
          >
            ⚙️
          </button>
          <button
            onClick={() => setSpiderDrawerOpen(!spiderDrawerOpen)}
            title="Spider Assistant"
            className={`toolbar-button spider-button ${spiderDrawerOpen ? 'active' : ''}`}
          >
            🕷️
          </button>
        </div>
      </div>

      {/* Status Bar */}
      <div className="status-bar">
        <span className="status-url">{navigation.currentUrl || 'No page loaded'}</span>
        {navigation.loading && <span className="status-loading">Loading...</span>}
      </div>

      {/* Main Content Area */}
      <div className="main-content">
        {/* Browser Viewport */}
        <div className={`browser-viewport ${spiderDrawerOpen ? 'with-drawer' : ''}`}>
          {/* Sidebar panels */}
          {showBookmarks && (
            <div className="sidebar-panel">
              <div className="panel-header">
                <h3>Bookmarks</h3>
                <button onClick={() => setShowBookmarks(false)}>×</button>
              </div>
              <div className="panel-content">
                {bookmarks.length === 0 ? (
                  <p>No bookmarks yet</p>
                ) : (
                  <ul className="bookmarks-list">
                    {bookmarks.map((bookmark, index) => (
                      <li key={index} onClick={() => navigate(bookmark.url)}>
                        <span className="bookmark-title">{bookmark.title}</span>
                        <span className="bookmark-url">{bookmark.url}</span>
                      </li>
                    ))}
                  </ul>
                )}
              </div>
            </div>
          )}

          {showHistory && (
            <div className="sidebar-panel">
              <div className="panel-header">
                <h3>History</h3>
                <button onClick={() => setShowHistory(false)}>×</button>
              </div>
              <div className="panel-content">
                {historyEntries.length === 0 ? (
                  <p>No history yet</p>
                ) : (
                  <ul className="history-list">
                    {[...historyEntries].reverse().slice(0, 50).map((entry, index) => (
                      <li key={index} onClick={() => navigate(entry.url)}>
                        <span className="history-title">{entry.title}</span>
                        <span className="history-url">{entry.url}</span>
                      </li>
                    ))}
                  </ul>
                )}
              </div>
            </div>
          )}

          {showSettings && (
            <div className="sidebar-panel">
              <div className="panel-header">
                <h3>Settings</h3>
                <button onClick={() => setShowSettings(false)}>×</button>
              </div>
              <div className="panel-content">
                <div className="settings-section">
                  <label>
                    <input
                      type="checkbox"
                      checked={settings.allow_local_network}
                      onChange={(e) => updateSettings({ allow_local_network: e.target.checked })}
                    />
                    Allow local network access
                  </label>
                  <p className="setting-description">
                    Enable access to localhost and private IP addresses (use with caution)
                  </p>
                </div>
                <div className="settings-section">
                  <label>
                    <input
                      type="checkbox"
                      checked={settings.private_mode}
                      onChange={(e) => updateSettings({ private_mode: e.target.checked })}
                    />
                    Private mode
                  </label>
                  <p className="setting-description">
                    Prevent Spider from accessing page context
                  </p>
                </div>
              </div>
            </div>
          )}

          {/* Iframe */}
          <iframe
            ref={iframeRef}
            src={getIframeSrc()}
            onLoad={handleIframeLoad}
            sandbox="allow-scripts allow-forms allow-popups allow-downloads allow-same-origin"
            className="browser-iframe"
            title="Browser content"
          />
        </div>

        {/* Spider Drawer */}
        {spiderDrawerOpen && (
          <div className="spider-drawer">
            <div className="spider-header">
              <h3>🕷️ Spider Assistant</h3>
              <button onClick={() => setSpiderDrawerOpen(false)} className="close-button">×</button>
            </div>

            <div className="spider-controls">
              <label className="spider-toggle">
                <input
                  type="checkbox"
                  checked={spiderContextEnabled && !settings.private_mode}
                  disabled={settings.private_mode}
                  onChange={(e) => setSpiderContextEnabled(e.target.checked)}
                />
                Use this page as context
              </label>
              {settings.private_mode && (
                <p className="spider-notice">Private mode enabled - context sharing disabled</p>
              )}
            </div>

            <div className="spider-actions">
              <button
                onClick={() => handleSpiderSend('summarize')}
                disabled={!navigation.currentUrl}
                className="spider-action-button"
              >
                📄 Summarize page
              </button>
              <button
                onClick={() => handleSpiderSend('extract')}
                disabled={!navigation.currentUrl}
                className="spider-action-button"
              >
                🔗 Extract links
              </button>
              <button
                onClick={() => handleSpiderSend('explain', selectedText)}
                disabled={!selectedText}
                className="spider-action-button"
                title={selectedText ? `Explain: "${selectedText.slice(0, 30)}..."` : 'Select text first'}
              >
                💡 Explain selection
              </button>
              <button
                onClick={clearSpiderChat}
                className="spider-action-button danger"
              >
                🗑️ Clear chat
              </button>
            </div>

            <div className="spider-messages">
              {spiderMessages.length === 0 ? (
                <div className="spider-welcome">
                  <p>👋 Hi! I'm Spider, your browser assistant.</p>
                  <p>Ask me anything or use the quick actions above!</p>
                </div>
              ) : (
                <>
                  {spiderMessages.map((msg, index) => (
                    <div key={index} className={`spider-message ${msg.role}`}>
                      <div className="message-content">{msg.content}</div>
                    </div>
                  ))}
                  <div ref={spiderMessagesEndRef} />
                </>
              )}
            </div>

            <form
              onSubmit={(e) => {
                e.preventDefault();
                handleSpiderSend('chat');
              }}
              className="spider-input-form"
            >
              <input
                type="text"
                value={spiderInput}
                onChange={(e) => setSpiderInput(e.target.value)}
                placeholder="Ask Spider..."
                className="spider-input"
              />
              <button type="submit" className="spider-send-button">Send</button>
            </form>
          </div>
        )}
      </div>
    </div>
  );
}

export default App;
