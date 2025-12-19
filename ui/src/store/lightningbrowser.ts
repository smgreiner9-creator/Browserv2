import { create } from 'zustand'
import { NewMessage, Lightningbrowsers } from '../types/Lightningbrowser'
import { persist, createJSONStorage } from 'zustand/middleware'

export interface LightningbrowserStore {
  lightningbrowsers: Lightningbrowsers
  addMessage: (msg: NewMessage) => void
  get: () => LightningbrowserStore
  set: (partial: LightningbrowserStore | Partial<LightningbrowserStore>) => void
}

const useLightningbrowserStore = create<LightningbrowserStore>()(
  persist(
    (set, get) => ({
      lightningbrowsers: { "New Lightningbrowser": [] },
      addMessage: (msg: NewMessage) => {
        const { lightningbrowsers } = get()
        const { lightningbrowser, author, content } = msg
        if (!lightningbrowsers[lightningbrowser]) {
          lightningbrowsers[lightningbrowser] = []
        }
        lightningbrowsers[lightningbrowser].push({ author, content })
        set({ lightningbrowsers })
      },

      get,
      set,
    }),
    {
      name: 'lightningbrowser', // unique name
      storage: createJSONStorage(() => sessionStorage), // (optional) by default, 'localStorage' is used
    }
  )
)

export default useLightningbrowserStore
