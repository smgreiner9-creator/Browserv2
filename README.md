# MicroBrowser - Hyperware Web Browser with Spider Assistant

A lightweight web browser built on Hyperware that provides proxy-based web browsing and integrated AI assistant functionality.

## Features

### Browser Capabilities
- **URL Navigation**: Full URL bar with automatic protocol handling (adds https:// by default)
- **Navigation Controls**: Back, Forward, Reload, and Home buttons
- **History Management**: Maintains last 20 pages in navigation stack, stores up to 100 entries persistently
- **Bookmarks**: Save and manage favorite pages
- **Proxy Rendering**: Works with iframe-blocking sites by fetching and rewriting content server-side
- **Resource Caching**: LRU cache (100 entries) for faster page loads
- **SSRF Protection**: Blocks access to private networks by default (configurable)
- **Sandboxed Rendering**: iframe with conservative sandbox policy

### Spider Assistant Integration
- **Chat Interface**: Interactive AI assistant in a side drawer
- **Context-Aware**: Optionally use current page content as context
- **Quick Actions**:
  - Summarize Page: Get 6-point summary with key takeaways
  - Extract Links: Pull out important links and steps from page
  - Explain Selection: Highlight text and get explanations
- **Privacy Controls**: Private mode prevents context sharing
- **Action Support**: Spider can trigger browser actions (navigate, bookmark, etc.)

## Architecture

### Backend (Rust/Wasm)
```
lightningbrowser/
├── src/
│   └── lib.rs          # Main process logic
├── Cargo.toml          # Dependencies
└── pkg/
    └── manifest.json   # Hyperware capabilities
```

**Key Modules:**
- `SSRF Protection`: IP filtering and URL validation
- `HTML Rewriter`: Rewrites all URLs to proxy through /p and /r endpoints
- `Text Extractor`: Extracts readable text for Spider context
- `Cache Manager`: LRU cache for pages and resources
- `Persistence`: KV-based storage for bookmarks, history, settings

**HTTP Routes:**
- `GET /` → UI index.html
- `GET /p?u=<url>` → Proxy and rewrite HTML page
- `GET /r?u=<url>` → Proxy resource (CSS, JS, images)
- `GET /bookmarks` → List all bookmarks
- `POST /bookmarks` → Add/remove bookmark
- `GET /history` → Get browsing history
- `POST /history` → Add history entry
- `GET /settings` → Get user settings
- `POST /settings` → Update settings
- `POST /spider/chat` → Spider chat endpoint
- `POST /spider/action` → Spider action endpoint

### Frontend (React/TypeScript)
```
ui/
├── src/
│   ├── App.tsx              # Main browser component
│   ├── App.css              # Styling
│   ├── store/
│   │   └── browser.ts       # Zustand state management
│   └── types/
│       └── Browser.ts       # TypeScript interfaces
└── package.json
```

**Components:**
- `BrowserChrome`: Top navigation bar with URL input
- `StatusBar`: Shows current URL and loading state
- `BrowserViewport`: Sandboxed iframe for page rendering
- `SidebarPanels`: Bookmarks, history, and settings overlays
- `SpiderDrawer`: AI assistant interface

## Build & Run

### Prerequisites
- Hyperware Kit installed: `cargo install --git https://github.com/hyperware-ai/kit --locked`
- Node.js 18+ and npm

### Build Steps

1. **Build the UI:**
```bash
cd ui
npm install
npm run build:copy
```

2. **Build the Rust process:**
```bash
cd ..
kit build lightningbrowser
```

3. **Start fake node (for local development):**
```bash
kit boot-fake-node
```

4. **Start the package:**
```bash
kit start-package lightningbrowser
```

5. **Access the browser:**
Open your browser to: `http://localhost:8080/lightningbrowser:lightningbrowser:template.os/`

## Usage

### Basic Navigation
1. Enter a URL in the address bar (e.g., `example.com` or `https://news.ycombinator.com`)
2. Press Enter or click Go
3. Use Back/Forward buttons to navigate history
4. Click Home (⌂) to go to example.com
5. Click Reload (↻) to refresh the page

### Bookmarks
1. Navigate to a page you want to bookmark
2. Click the star (★) button in the toolbar
3. Click the bookmarks (📚) button to view all bookmarks
4. Click any bookmark to navigate to it
5. Click the star again to remove a bookmark

### History
1. Click the history (🕐) button to view recent pages
2. Shows last 50 entries from most recent
3. Click any entry to navigate back to that page

### Settings
1. Click the settings (⚙️) button
2. **Allow local network access**: Enable to browse localhost and private IPs (disabled by default for security)
3. **Private mode**: Prevents Spider from accessing page context

### Spider Assistant
1. Click the Spider (🕷️) button to open the assistant drawer
2. **Enable context**: Toggle "Use this page as context" to let Spider analyze the current page
3. **Quick actions**:
   - Click "📄 Summarize page" for a quick summary
   - Click "🔗 Extract links" to pull out key links and steps
   - Select text on the page, then click "💡 Explain selection"
4. **Chat**: Type questions in the input box and press Send
5. **Clear chat**: Click "🗑️ Clear chat" to start fresh

## Security Features

### SSRF Protection
- Only http:// and https:// schemes allowed
- Blocks localhost (127.0.0.0/8) by default
- Blocks private networks (10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16) by default
- Blocks link-local addresses (169.254.0.0/16)
- Explicit setting required to allow local network access

### Resource Limits
- Max HTML size: 10MB
- Max resource size: 20MB
- Request timeout: 20 seconds
- Max redirect chains: 5
- Cache size limit: 100 entries

### Iframe Sandboxing
```html
sandbox="allow-scripts allow-forms allow-popups allow-downloads allow-same-origin"
```

### Spider Privacy
- Context sharing disabled by default
- Private mode blocks all context access
- No cookies persisted by default
- Max text sent to Spider: 50KB

## Known Limitations

### Sites That Won't Work
1. **Complex SPAs**: Heavy JavaScript SPAs that modify URLs without navigation may have issues
2. **Strict CSP**: Sites with Content-Security-Policy that block inline scripts
3. **Service Workers**: Pages relying on service workers won't function properly
4. **WebSockets**: Real-time WebSocket connections won't proxy correctly
5. **Media Streaming**: Live video/audio streams may not work
6. **Auth Flows**: Complex OAuth flows that check referrers may break

### Proxy Limitations
1. **Relative URL Edge Cases**: Some unusual relative URL patterns may not rewrite correctly
2. **Dynamic Content**: JavaScript-generated URLs after page load won't auto-proxy
3. **CSS @import**: Nested CSS imports may not fully resolve
4. **Same-origin checks**: Sites that verify same-origin may detect the proxy

### Spider Limitations
1. **Mock Responses**: Currently returns mock responses (not connected to real AI service)
2. **Context Extraction**: Can't extract text from cross-origin iframes due to browser restrictions
3. **Selection Detection**: Text selection works with polling, not 100% reliable

## Future Enhancements

- [ ] Actual Spider/AI service integration (currently mock responses)
- [ ] DNS resolution for SSRF protection (check resolved IPs)
- [ ] Cookie jar support with opt-in persistence
- [ ] User-agent customization
- [ ] Download manager
- [ ] Tab support (multiple browser instances)
- [ ] Search engine integration (convert queries to URLs)
- [ ] PDF viewer
- [ ] Developer tools integration
- [ ] Better SPA support with pushState detection
- [ ] WebSocket proxy support

## Testing

### Acceptance Tests

**Browser Tests:**
```bash
# Test basic navigation
1. Navigate to https://example.com
2. Navigate to https://news.ycombinator.com
3. Test back/forward buttons
4. Bookmark a page
5. Check history after 5+ navigations
6. Try to access http://127.0.0.1 (should be blocked)
7. Enable "Allow local network" and retry (should work)
```

**Spider Tests:**
```bash
1. Open Spider drawer
2. Send a chat message
3. Navigate to a page, enable context, click "Summarize page"
4. Select text and click "Explain selection"
5. Enable private mode and verify context is disabled
6. Click "Clear chat" and verify messages are removed
```

### Sites to Test With
- https://example.com (simple HTML)
- https://news.ycombinator.com (works well with proxy)
- https://lite.cnn.com (lightweight news)
- https://old.reddit.com (works better than new Reddit)
- https://github.com (complex but mostly works)

## Manifest Capabilities

```json
{
  "request_networking": true,
  "request_capabilities": [
    "http-server:distro:sys",  // Serve UI and handle HTTP routes
    "http-client:distro:sys",  // Fetch external URLs
    "vfs:distro:sys",          // Virtual file system
    "kv:distro:sys"            // Key-value store for persistence
  ]
}
```

## Folder Structure

```
lightningbrowser/
├── README.md                  # This file
├── metadata.json              # Package metadata
├── Cargo.toml                 # Workspace Cargo.toml
├── lightningbrowser/          # Rust process
│   ├── Cargo.toml
│   └── src/
│       └── lib.rs            # ~960 lines of browser logic
├── pkg/
│   ├── manifest.json         # Hyperware manifest
│   └── ui/                   # Built frontend (after npm run build:copy)
└── ui/                       # React frontend source
    ├── package.json
    ├── src/
    │   ├── App.tsx
    │   ├── App.css
    │   ├── store/
    │   │   └── browser.ts
    │   └── types/
    │       └── Browser.ts
    └── dist/                 # Build output
```

## License

MIT

## Contributing

Contributions welcome! Please test thoroughly with multiple websites before submitting PRs.

## Support

For issues or questions, please open an issue on the repository.

---

**Built with Hyperware Kit** - A lightweight browser for the decentralized web
