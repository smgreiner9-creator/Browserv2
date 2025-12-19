export interface Bookmark {
  url: string;
  title: string;
  timestamp: number;
}

export interface HistoryEntry {
  url: string;
  title: string;
  timestamp: number;
}

export interface Settings {
  allow_local_network: boolean;
  private_mode: boolean;
}

export interface SpiderChatMessage {
  role: 'user' | 'assistant';
  content: string;
  timestamp: number;
}

export interface PageContext {
  url: string;
  title: string;
  text: string;
}

export interface SpiderChatRequest {
  message: string;
  mode: 'chat' | 'summarize' | 'extract' | 'explain';
  page?: PageContext;
  selection?: string;
}

export interface SpiderActionRequest {
  action: 'open_url' | 'bookmark' | 'copy' | 'note';
  payload: any;
}

export interface SpiderResponse {
  reply: string;
  actions: any[];
}
