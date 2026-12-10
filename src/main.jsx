import React from 'react'
import ReactDOM from 'react-dom/client'
import { installBridge } from './lib/bridge'
import App from './App.jsx'
import './index.css'

installBridge()

// WebKit draws the accent focus ring after a mouse click. A pointer press
// marks the session so that ring stays hidden until the keyboard is used.
const root = document.documentElement
window.addEventListener('pointerdown', () => root.classList.add('using-pointer'), true)
window.addEventListener('keydown', (e) => {
  if (e.key === 'Tab' || e.key === 'Enter' || e.key === ' ' || e.key.startsWith('Arrow')) {
    root.classList.remove('using-pointer')
  }
}, true)

ReactDOM.createRoot(document.getElementById('root')).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
)