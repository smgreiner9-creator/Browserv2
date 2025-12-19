import { create } from 'zustand';
import { Bookmark, HistoryEntry, Settings, SpiderChatMessage } from '../types/Browser';

const BASE_URL = import.meta.env.BASE_URL || '';

interface NavigationState {
  history: string[];
  currentIndex: number;
  currentUrl: string;
  currentTitle: string;
  loading: boolean;
}

interface BrowserStore {
  // Navigation
  navigation: NavigationState;
  navigate: (url: string) => void;
  goBack: () => void;
  goForward: () => void;
  reload: () => void;
  goHome: () => void;
  setLoading: (loading: boolean) => void;
  setCurrentTitle: (title: string) => void;

  // Bookmarks
  bookmarks: Bookmark[];
  loadBookmarks: () => Promise<void>;
  addBookmark: (url: string, title: string) => Promise<void>;
  removeBookmark: (url: string) => Promise<void>;
  isBookmarked: (url: string) => boolean;

  // History
  historyEntries: HistoryEntry[];
  loadHistory: () => Promise<void>;
  addHistoryEntry: (url: string, title: string) => Promise<void>;

  // Settings
  settings: Settings;
  loadSettings: () => Promise<void>;
  updateSettings: (settings: Partial<Settings>) => Promise<void>;

  // Spider
  spiderDrawerOpen: boolean;
  spiderMessages: SpiderChatMessage[];
  spiderContextEnabled: boolean;
  setSpiderDrawerOpen: (open: boolean) => void;
  setSpiderContextEnabled: (enabled: boolean) => void;
  addSpiderMessage: (role: 'user' | 'assistant', content: string) => void;
  clearSpiderChat: () => void;
  sendSpiderChat: (message: string, mode: string, selection?: string) => Promise<void>;
}

const normalizeUrl = (input: string): string => {
  let url = input.trim();
  if (!url) return 'https://example.com';

  // If it doesn't have a protocol, add https://
  if (!url.match(/^https?:\/\//i)) {
    url = 'https://' + url;
  }

  return url;
};

const useBrowserStore = create<BrowserStore>((set, get) => ({
  // Navigation state
  navigation: {
    history: [],
    currentIndex: -1,
    currentUrl: '',
    currentTitle: 'New Tab',
    loading: false,
  },

  navigate: (inputUrl: string) => {
    const url = normalizeUrl(inputUrl);
    const { navigation } = get();

    // Add to history stack
    const newHistory = navigation.history.slice(0, navigation.currentIndex + 1);
    newHistory.push(url);

    // Keep only last 20 entries
    if (newHistory.length > 20) {
      newHistory.shift();
    }

    set({
      navigation: {
        ...navigation,
        history: newHistory,
        currentIndex: newHistory.length - 1,
        currentUrl: url,
        loading: true,
      },
    });

    // Add to persistent history
    get().addHistoryEntry(url, navigation.currentTitle);
  },

  goBack: () => {
    const { navigation } = get();
    if (navigation.currentIndex > 0) {
      const newIndex = navigation.currentIndex - 1;
      const url = navigation.history[newIndex];

      set({
        navigation: {
          ...navigation,
          currentIndex: newIndex,
          currentUrl: url,
          loading: true,
        },
      });
    }
  },

  goForward: () => {
    const { navigation } = get();
    if (navigation.currentIndex < navigation.history.length - 1) {
      const newIndex = navigation.currentIndex + 1;
      const url = navigation.history[newIndex];

      set({
        navigation: {
          ...navigation,
          currentIndex: newIndex,
          currentUrl: url,
          loading: true,
        },
      });
    }
  },

  reload: () => {
    const { navigation } = get();
    set({
      navigation: {
        ...navigation,
        loading: true,
      },
    });
    // The iframe will reload automatically when we toggle loading state
  },

  goHome: () => {
    get().navigate('https://example.com');
  },

  setLoading: (loading: boolean) => {
    const { navigation } = get();
    set({
      navigation: {
        ...navigation,
        loading,
      },
    });
  },

  setCurrentTitle: (title: string) => {
    const { navigation } = get();
    set({
      navigation: {
        ...navigation,
        currentTitle: title,
      },
    });
  },

  // Bookmarks
  bookmarks: [],

  loadBookmarks: async () => {
    try {
      const response = await fetch(`${BASE_URL}/bookmarks`);
      const bookmarks = await response.json();
      set({ bookmarks });
    } catch (error) {
      console.error('Failed to load bookmarks:', error);
    }
  },

  addBookmark: async (url: string, title: string) => {
    try {
      await fetch(`${BASE_URL}/bookmarks`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ url, title, add: true }),
      });
      await get().loadBookmarks();
    } catch (error) {
      console.error('Failed to add bookmark:', error);
    }
  },

  removeBookmark: async (url: string) => {
    try {
      await fetch(`${BASE_URL}/bookmarks`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ url, title: '', add: false }),
      });
      await get().loadBookmarks();
    } catch (error) {
      console.error('Failed to remove bookmark:', error);
    }
  },

  isBookmarked: (url: string) => {
    return get().bookmarks.some(b => b.url === url);
  },

  // History
  historyEntries: [],

  loadHistory: async () => {
    try {
      const response = await fetch(`${BASE_URL}/history`);
      const historyEntries = await response.json();
      set({ historyEntries });
    } catch (error) {
      console.error('Failed to load history:', error);
    }
  },

  addHistoryEntry: async (url: string, title: string) => {
    try {
      await fetch(`${BASE_URL}/history`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ url, title }),
      });
    } catch (error) {
      console.error('Failed to add history entry:', error);
    }
  },

  // Settings
  settings: {
    allow_local_network: false,
    private_mode: false,
  },

  loadSettings: async () => {
    try {
      const response = await fetch(`${BASE_URL}/settings`);
      const settings = await response.json();
      set({ settings });
    } catch (error) {
      console.error('Failed to load settings:', error);
    }
  },

  updateSettings: async (newSettings: Partial<Settings>) => {
    try {
      const updatedSettings = { ...get().settings, ...newSettings };
      await fetch(`${BASE_URL}/settings`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(updatedSettings),
      });
      set({ settings: updatedSettings });
    } catch (error) {
      console.error('Failed to update settings:', error);
    }
  },

  // Spider
  spiderDrawerOpen: false,
  spiderMessages: [],
  spiderContextEnabled: false,

  setSpiderDrawerOpen: (open: boolean) => {
    set({ spiderDrawerOpen: open });
  },

  setSpiderContextEnabled: (enabled: boolean) => {
    set({ spiderContextEnabled: enabled });
  },

  addSpiderMessage: (role: 'user' | 'assistant', content: string) => {
    const message: SpiderChatMessage = {
      role,
      content,
      timestamp: Date.now(),
    };
    set({ spiderMessages: [...get().spiderMessages, message] });
  },

  clearSpiderChat: () => {
    set({ spiderMessages: [] });
  },

  sendSpiderChat: async (message: string, mode: string, selection?: string) => {
    const { spiderContextEnabled, navigation, addSpiderMessage } = get();

    // Add user message
    addSpiderMessage('user', message);

    try {
      // Prepare request
      const requestBody: any = {
        message,
        mode,
        selection,
      };

      // Include page context if enabled
      if (spiderContextEnabled && navigation.currentUrl && mode !== 'chat') {
        // In a real implementation, we'd extract text from the iframe
        // For now, we'll just pass the URL and title
        requestBody.page = {
          url: navigation.currentUrl,
          title: navigation.currentTitle,
          text: '', // Would be extracted from page
        };
      }

      const response = await fetch(`${BASE_URL}/spider/chat`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(requestBody),
      });

      const data = await response.json();

      // Add assistant response
      addSpiderMessage('assistant', data.reply);

      // Handle any actions
      if (data.actions && data.actions.length > 0) {
        for (const action of data.actions) {
          // Handle actions (open_url, bookmark, etc.)
          if (action.type === 'open_url') {
            get().navigate(action.url);
          }
        }
      }
    } catch (error) {
      console.error('Failed to send spider chat:', error);
      addSpiderMessage('assistant', 'Sorry, I encountered an error. Please try again.');
    }
  },
}));

export default useBrowserStore;
