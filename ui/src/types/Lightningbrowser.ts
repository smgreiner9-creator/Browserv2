export interface LightningbrowserMessage {
  author: string
  content: string
}

export interface NewMessage {
  lightningbrowser: string
  author: string
  content: string
}

export interface SendLightningbrowserMessage {
  Send: {
    target: string
    message: string
  }
}

// Lightningbrowsers consists of a map of counterparty to an array of messages
export interface Lightningbrowsers {
  [counterparty: string]: LightningbrowserMessage[]
}
