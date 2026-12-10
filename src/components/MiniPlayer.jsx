import { useState, useEffect, useRef, useCallback } from 'react'
import { useQueue } from '../context/QueueContext'
import { useSettings } from '../context/SettingsContext'
import { useDownloads } from '../context/DownloadContext'
import { useLikedSongs } from '../context/LikedSongsContext'
import LikeButton from './music/LikeButton'
import BraccatoLyrics from './music/BraccatoLyrics'
import CoverShader from './music/CoverShader'
import { pushMediaFocus, currentMediaFocus } from '../mediaFocus'

const LYRIC_MOTIONS = [
  { id: 'karaoke', label: 'Karaoke' },
  { id: 'rise', label: 'Rise' },
  { id: 'glow', label: 'Glow' },
  { id: 'bounce', label: 'Bounce' },
  { id: 'fade', label: 'Fade' },
]

function coverWashStyle(wash) {
  if (!wash || !wash.top || !wash.mid || !wash.bottom) return undefined
  return {
    background: `linear-gradient(180deg, rgb(${wash.top}) 0%, rgb(${wash.mid}) 46%, rgb(${wash.bottom}) 100%)`,
  }
}

function parseRgb(value) {
  const match = String(value || '').match(/(\d+)\s*,\s*(\d+)\s*,\s*(\d+)/)
  if (!match) return null
  return [Number(match[1]), Number(match[2]), Number(match[3])]
}

// The palette's "top" is already the cover color at half strength. Lift it
// back toward the real hue for a soft edge glow and a readable progress line.
function songBarVars(wash) {
  const rgb = parseRgb(wash && wash.top)
  if (!rgb) return undefined
  const vivid = rgb.map((n) => Math.min(255, Math.round(n * 2)))
  const line = vivid.map((n) => Math.round(n * 0.38 + 255 * 0.62))
  return {
    '--song': vivid.join(' '),
    '--song-line': line.join(' '),
  }
}

function trackCover(track) {
  if (!track) return ''
  const thumb = track.thumbnail || ''
  if (thumb.startsWith('ytfile://') || thumb.startsWith('data:')) return thumb
  const id = track.videoId && /^[A-Za-z0-9_-]{11}$/.test(track.videoId) ? track.videoId : ''
  // Saved songs use the cover stored beside the library. That file is what
  // the shader and the wash read when the network is down.
  if (id && (track.filePath || track.localUrl)) return `https://i.ytimg.com/vi/${id}/hqdefault.jpg`
  if (thumb) return thumb
  if (id) return `https://i.ytimg.com/vi/${id}/hqdefault.jpg`
  return ''
}

function useCoverSrc(src) {
  const [shown, setShown] = useState('')
  useEffect(() => {
    if (!src) { setShown(''); return undefined }
    let alive = true
    setShown('')
    if (src.startsWith('data:')) { setShown(src); return () => { alive = false } }
    if (!window.electronAPI?.coverImage) { setShown(src); return () => { alive = false } }
    Promise.resolve(window.electronAPI.coverImage(src))
      .then((data) => { if (alive) setShown(data || '') })
      .catch(() => { if (alive) setShown('') })
    return () => { alive = false }
  }, [src])
  return shown
}

function SongWash({ src }) {
  const shown = useCoverSrc(src)
  if (!shown) return null
  return (
    <span className="song-wash" aria-hidden="true">
      <img src={shown} alt="" />
    </span>
  )
}

function fmt(t) {
  if (!t || !isFinite(t)) return '0:00'
  const m = Math.floor(t / 60)
  const s = Math.floor(t % 60)
  return `${m}:${String(s).padStart(2, '0')}`
}

const Icon = {
  play: <path d="M8 5v14l11-7z" />,
  pause: <path d="M6 5h4v14H6zM14 5h4v14h-4z" />,
  prev: <path d="M6 6h2v12H6zm12 0v12l-9-6z" />,
  next: <path d="M16 6h2v12h-2zM6 6l9 6-9 6z" />,
  shuffle: <path d="M17 3h4v4h-2V6.414l-4.293 4.293-1.414-1.414L17.586 5H17V3zM3 5h4.586l3.707 3.707-1.414 1.414L6.586 7H3V5zm14 12h-2v-2h2v-.586l2-2V21h-4v-2h2v-.586l-4.293-4.293 1.414-1.414L17 15.414V17zM3 17h3.586l3.707-3.707 1.414 1.414L7.586 19H3v-2z" />,
  repeat: <path d="M7 7h10v3l4-4-4-4v3H5v6h2V7zm10 10H7v-3l-4 4 4 4v-3h12v-6h-2v4z" />,
  repeatOne: <path d="M7 7h10v3l4-4-4-4v3H5v6h2V7zm10 10H7v-3l-4 4 4 4v-3h12v-6h-2v4zm-4-2V9h-1l-2 1v1h1.5v4H13z" />,
  volume: <path d="M3 10v4h4l5 5V5L7 10H3zm13.5 2A4.5 4.5 0 0014 7.97v8.05A4.47 4.47 0 0016.5 12z" />,
  mute: <path d="M3 10v4h4l5 5V5L7 10H3zm18.5-1.5l-1.5 1.5 1.5 1.5-1 1L19 11l-1.5 1.5-1-1L18 10l-1.5-1.5 1-1L19 9l1.5-1.5z" />,
  chevron: <path d="M7.41 15.41L12 10.83l4.59 4.58L18 14l-6-6-6 6z" />,
}

function StillCover({ src, className }) {
  const shown = useCoverSrc(src)
  if (!shown) return <div className={`${className || ''} bg-white/10`} />
  return <img src={shown} alt="" className={className} />
}

function CoverArt({ src, className = '' }) {
  const shown = useCoverSrc(src)
  return (
    <span className={`group/cover relative block shrink-0 overflow-hidden ${className}`}>
      {shown ? (
        <img src={shown} alt="" className="h-full w-full object-cover" />
      ) : (
        <span className="block h-full w-full bg-black/10 dark:bg-white/10" />
      )}
      <span className="pointer-events-none absolute inset-0 flex items-center justify-center bg-black/50 text-white opacity-0 transition-opacity group-hover/cover:opacity-100">
        <svg viewBox="0 0 24 24" className="h-4 w-4" fill="none" stroke="currentColor" strokeWidth="2.4" aria-hidden>
          <path d="M6 14l6-6 6 6" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </span>
    </span>
  )
}

function Btn({ name, children, onClick, active, label, className = '', tone = 'default' }) {
  const hover = tone === 'onDark' ? 'hover:bg-white/10' : 'hover:bg-black/[0.06] dark:hover:bg-white/10'
  const color = active
    ? 'text-yt-red'
    : tone === 'onDark'
      ? 'text-white/80 hover:text-white'
      : 'text-gray-600 dark:text-gray-300'
  return (
    <button
      onClick={onClick}
      aria-label={label}
      title={label}
      className={`flex items-center justify-center rounded-full p-1.5 transition-colors ${hover} ${color} ${className}`}
    >
      {children}
    </button>
  )
}

// Lyrics are compared against the playhead with a tiny lead so a line/word
// flips the instant it is sung rather than a frame late. These stay small
// because the playhead itself is sampled every animation frame.
const LINE_LEAD = 0.06
const WORD_LEAD = 0.02

function LyricCredit({ footer, className }) {
  if (footer.includes('lrc.red')) {
    return <p className={className}><a href="https://lrc.red" target="_blank" rel="noreferrer" className="underline">{footer}</a></p>
  }
  return <p className={className}>{footer}</p>
}

// Timed-lyrics view. Highlights the line matching the playhead and keeps it
// centred. Falls back to plain (untimed) text when no timing is available.
// `ambient` renders the large, light-on-dark variant used by ambient mode.
//
// The playhead is sampled every animation frame from the live <audio> clock
// (`getTime`) instead of the ~4 Hz `timeupdate` value, so lines and words land
// on the beat rather than stepping in 250 ms jumps. The component re-renders
// only when the active line or the number of sung words actually changes.
// `offset` (seconds) shifts the lyrics later (+) or earlier (−) to line them up
// with a recording whose intro differs from the lyric source.
function LyricsView({ synced, plain, footer, currentTime, getTime, offset = 0, ambient = false, onSeek, animation = 'karaoke' }) {
  const boxRef = useRef(null)
  const activeRef = useRef(null)
  const nowRef = useRef(null)
  const hasSynced = !!(synced && synced.length)

  // Active line = last one whose timestamp has passed; `words` = how many of
  // that line's words have been sung.
  const markFor = useCallback((t) => {
    let line = -1
    if (hasSynced) {
      for (let i = 0; i < synced.length; i++) {
        if (synced[i].t <= t + LINE_LEAD) line = i
        else break
      }
    }
    let words = 0
    const ws = line >= 0 ? synced[line].words : null
    if (ws) {
      for (let j = 0; j < ws.length; j++) {
        if (ws[j].t <= t + WORD_LEAD) words = j + 1
        else break
      }
    }
    return { line, words }
  }, [synced, hasSynced])

  const [mark, setMark] = useState({ line: -1, words: 0 })

  // High-resolution path: follow the live audio clock every frame. Besides
  // advancing the active line/word, this drives the smooth karaoke fill: the
  // word being sung gets a `--p` custom property (0%..100%) advanced from its
  // own start/end timestamps, so the highlight sweeps across it as it is sung.
  useEffect(() => {
    if (!hasSynced || !getTime) return
    let raf = 0
    const loop = () => {
      const t = getTime() - offset
      const next = markFor(t)
      setMark((prev) => (prev.line === next.line && prev.words === next.words ? prev : next))
      const el = nowRef.current
      const ws = next.line >= 0 ? synced[next.line].words : null
      if (el && ws && next.words > 0) {
        const w = ws[next.words - 1]
        const end = w.end != null ? w.end : (ws[next.words] ? ws[next.words].t : w.t + 0.5)
        const p = end > w.t ? Math.max(0, Math.min(1, (t - w.t) / (end - w.t))) : 1
        el.style.setProperty('--p', `${(p * 100).toFixed(1)}%`)
      }
      raf = requestAnimationFrame(loop)
    }
    raf = requestAnimationFrame(loop)
    return () => cancelAnimationFrame(raf)
  }, [hasSynced, getTime, markFor, offset, synced])

  // Fallback path when there's no live clock: follow the parent's `currentTime`.
  useEffect(() => {
    if (!hasSynced || getTime) return
    setMark(markFor(currentTime - offset))
  }, [hasSynced, getTime, markFor, offset, currentTime])

  const activeIdx = mark.line

  // Click-to-seek: jumping to a lyric line plays the song from that point.
  // Lyric times are source times, so add the user's offset to land on the
  // matching audio position (the inverse of how the highlight is computed).
  const canSeek = typeof onSeek === 'function'
  const goTo = useCallback((t) => {
    if (!canSeek || !isFinite(t)) return
    onSeek(Math.max(0, t + offset))
  }, [canSeek, onSeek, offset])

  useEffect(() => {
    const box = boxRef.current
    const el = activeRef.current
    if (!box || !el) return
    box.scrollTo({ top: el.offsetTop - box.clientHeight / 2 + el.clientHeight / 2, behavior: 'smooth' })
  }, [activeIdx])

  const motionCls = animation === 'still'
    ? 'lrc-anim-still'
    : `lrc-anim-${LYRIC_MOTIONS.some((item) => item.id === animation) ? animation : 'karaoke'}`
  const boxCls = ambient
    ? `lrc-ambient ${motionCls} w-full h-full overflow-y-auto px-1 sm:px-2 py-4 text-left`
    : `${motionCls} w-full h-56 rounded-2xl bg-black/[0.03] dark:bg-white/[0.05] border border-black/5 dark:border-white/10 overflow-y-auto px-4 py-3 text-left`
  const lineCls = ambient
    ? 'py-2 text-xl sm:text-2xl lg:text-3xl leading-snug'
    : 'py-1 text-sm leading-relaxed'

  if (hasSynced) {
    return (
      <div ref={boxRef} className={boxCls}>
        {synced.map((line, i) => {
          const state = i === activeIdx ? 'active' : i < activeIdx ? 'past' : 'future'
          const words = line.words
          // Only the active line gets per-word spans (cheap + gives the karaoke
          // wipe); other lines render as plain text.
          if (i === activeIdx && words && words.length) {
            return (
              <p
                key={i}
                ref={activeRef}
                onClick={canSeek ? () => goTo(line.t) : undefined}
                className={`lrc-line lrc-line-active ${lineCls}${canSeek ? ' lrc-clickable' : ''}`}
              >
                {words.map((wd, j) => {
                  const on = j < mark.words
                  const isNow = j === mark.words - 1
                  // Use the source's own separator when it has one (so CJK lyrics
                  // don't get spurious spaces); otherwise fall back to a space.
                  const sep = wd.sep != null ? wd.sep : (j < words.length - 1 ? ' ' : '')
                  return (
                    <span key={j}>
                      <span
                        ref={isNow ? nowRef : null}
                        onClick={canSeek ? (e) => { e.stopPropagation(); goTo(wd.t) } : undefined}
                        className={`lrc-word${on ? ' lrc-word-on' : ''}${isNow ? ' lrc-word-now' : ''}${wd.bg ? ' lrc-word-bg' : ''}${canSeek ? ' lrc-clickable-word' : ''}`}
                      >{wd.w}</span>
                      {sep}
                    </span>
                  )
                })}
              </p>
            )
          }
          return (
            <p
              key={i}
              ref={i === activeIdx ? activeRef : null}
              onClick={canSeek ? () => goTo(line.t) : undefined}
              className={`lrc-line lrc-line-${state} ${lineCls}${canSeek ? ' lrc-clickable' : ''}`}
            >
              {line.text || '\u00A0'}
            </p>
          )
        })}
        {footer && <LyricCredit footer={footer} className={`mt-3 text-xs ${ambient ? 'text-white/40' : 'text-gray-400 dark:text-gray-500'}`} />}
      </div>
    )
  }

  return (
    <div ref={boxRef} className={boxCls}>
      <p className={`whitespace-pre-line ${ambient ? 'text-base sm:text-lg leading-relaxed text-white/85' : 'text-sm leading-relaxed text-gray-700 dark:text-gray-200'}`}>{plain}</p>
      {footer && <LyricCredit footer={footer} className={`mt-3 text-xs ${ambient ? 'text-white/40' : 'text-gray-400 dark:text-gray-500'}`} />}
    </div>
  )
}

// Nudge control for when the lyric source runs a little ahead of or behind the
// recording (different master/intro). Persisted by the parent. Uses functional
// updates so quick successive clicks accumulate correctly.
function LyricMotion({ value, onChange, disabled, ambient }) {
  const txt = ambient ? 'text-white/60' : 'text-gray-400 dark:text-gray-500'
  const field = ambient
    ? 'bg-white/10 text-white/80'
    : 'bg-black/[0.05] dark:bg-white/[0.08] text-gray-600 dark:text-gray-300'
  return (
    <label className={`inline-flex items-center gap-2 text-[11px] ${txt} ${disabled ? 'opacity-50' : ''}`}>
      <span className="uppercase tracking-wider opacity-80">Motion</span>
      <select
        aria-label="Lyrics animation"
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(e.target.value)}
        className={`rounded-full px-2.5 py-1 text-[11px] outline-none ${field}`}
      >
        {LYRIC_MOTIONS.map((item) => (
          <option key={item.id} value={item.id}>{item.label}</option>
        ))}
      </select>
    </label>
  )
}

function SyncControl({ offset, onChange, ambient }) {
  const clamp = (v) => Math.max(-3, Math.min(3, Math.round(v * 100) / 100))
  const btn = ambient
    ? 'bg-white/10 hover:bg-white/20 text-white/80'
    : 'bg-black/[0.05] dark:bg-white/[0.08] hover:bg-black/[0.1] dark:hover:bg-white/[0.14] text-gray-600 dark:text-gray-300'
  const txt = ambient ? 'text-white/60' : 'text-gray-400 dark:text-gray-500'
  return (
    <div className={`flex items-center justify-center gap-2 text-[11px] ${txt}`}>
      <span className="uppercase tracking-wider opacity-80">Sync</span>
      <button
        type="button"
        onClick={() => onChange((v) => clamp(v - 0.05))}
        aria-label="Lyrics earlier"
        title="Lyrics earlier"
        className={`w-6 h-6 rounded-full flex items-center justify-center leading-none transition-colors ${btn}`}
      >−</button>
      <span className="tabular-nums w-12 text-center">{offset > 0 ? '+' : ''}{offset.toFixed(2)}s</span>
      <button
        type="button"
        onClick={() => onChange((v) => clamp(v + 0.05))}
        aria-label="Lyrics later"
        title="Lyrics later"
        className={`w-6 h-6 rounded-full flex items-center justify-center leading-none transition-colors ${btn}`}
      >+</button>
    </div>
  )
}

// Full-screen "Now Playing" player: large cover art (or lyrics), a seek bar
// with elapsed/total time, the whole transport, and volume. Opened from the
// sheet's maximise button or with `F`; the close button or Esc dismisses it.
// It reuses the ambient styling so both dark, immersive views stay in step.
function PlayerBackdrop({ thumbnail, wash, shader, audio, playing, blur, solid }) {
  const scrim = wash ? 'from-black/20 via-black/35 to-black/55' : 'from-black/40 via-black/55 to-black/85'
  return (
    <>
      {solid ? <div className="absolute inset-0 bg-black" /> : null}
      {shader && thumbnail ? (
        <CoverShader url={thumbnail} audio={audio} playing={playing} />
      ) : null}
      {!shader && blur && thumbnail ? (
        <img
          src={thumbnail}
          alt=""
          referrerPolicy="no-referrer"
          className={`ambient-img absolute inset-0 w-full h-full object-cover scale-125 blur-3xl ${solid ? 'opacity-100' : wash ? 'opacity-30' : 'opacity-50'}`}
        />
      ) : null}
      {!shader && !thumbnail ? <div className="absolute inset-0 bg-neutral-950" /> : null}
      {!solid && (shader || blur) ? (
        <div className={`absolute inset-0 pointer-events-none bg-gradient-to-b ${scrim}`} />
      ) : null}
    </>
  )
}

function LyricBody({ showLyrics, currentTime, getTime, offset, onSeek, animation, audio, duration, still }) {
  if (!showLyrics || showLyrics.loading) {
    return (
      <div className="h-full flex items-center justify-center gap-2 text-sm text-white/60">
        <svg viewBox="0 0 24 24" className="w-5 h-5 animate-spin text-yt-red" fill="none">
          <circle cx="12" cy="12" r="9" stroke="currentColor" strokeWidth="3" opacity="0.3" />
          <path d="M21 12a9 9 0 00-9-9" stroke="currentColor" strokeWidth="3" strokeLinecap="round" />
        </svg>
        Loading lyrics…
      </div>
    )
  }
  const rich = !!(showLyrics.ok && ((showLyrics.ttml) || (showLyrics.synced && showLyrics.synced.length)))
  if (rich) {
    return (
      <BraccatoLyrics
        ttml={showLyrics.ttml || ''}
        lines={showLyrics.synced}
        durationMs={Math.round((duration || 0) * 1000)}
        offset={offset}
        audio={audio}
        onSeek={onSeek}
        still={still}
        footer={showLyrics.footer}
      />
    )
  }
  if (showLyrics.ok) {
    return (
      <LyricsView
        ambient
        synced={showLyrics.synced}
        plain={showLyrics.text}
        footer={showLyrics.footer}
        currentTime={currentTime}
        getTime={getTime}
        offset={offset}
        onSeek={onSeek}
        animation={animation}
      />
    )
  }
  return (
    <div className="h-full flex flex-col items-center justify-center text-center gap-2 text-white/50">
      <svg viewBox="0 0 24 24" className="w-8 h-8" fill="currentColor"><path d="M12 3v10.55A4 4 0 1014 17V7h4V3h-6z" /></svg>
      <p className="text-sm">{showLyrics.reason || 'Lyrics not available'}</p>
    </div>
  )
}

function FullPlayer({
  current, source, playing, loading,
  currentTime, duration, volume, shuffle, repeat,
  toggle, next, prev, seek, setVolume, setShuffle, cycleRepeat,
  view, setView, onClose, onAmbient, cover,
  showLyrics, hasSynced, getTime, lyricOffset, setLyricOffset,
  lyricMotion, setLyricMotion, motionOff,
  apple, liked, onLike, onDownload, wash,
  shader, audio, onToggleShader,
}) {
  const pct = duration ? (currentTime / duration) * 100 : 0
  const tabCls = (on) => `px-3.5 py-1 rounded-full text-xs font-medium transition-colors ${on ? 'bg-white text-gray-900 shadow-sm' : 'text-white/70 hover:text-white hover:bg-white/10'}`
  const artSrc = useCoverSrc(cover)
  const artBlock = view === 'art' ? (
    artSrc ? (
      <img
        src={artSrc}
        alt=""
        className={`object-cover shadow-2xl transition-transform duration-700 ease-out ${playing ? 'scale-100' : 'scale-95 opacity-90'} ${apple ? 'w-[min(72vw,440px)] aspect-square rounded-2xl' : 'rounded-2xl w-44 h-44 sm:w-64 sm:h-64 md:w-80 md:h-80'}`}
      />
    ) : (
      <div className={`${apple ? 'w-[min(72vw,440px)] aspect-square' : 'w-44 h-44 sm:w-64 sm:h-64 md:w-80 md:h-80'} rounded-2xl bg-white/10`} />
    )
  ) : (
    <div className={`w-full min-h-0 overflow-hidden ${apple ? (view === 'lyrics' ? 'flex-1' : '') : 'flex-1 max-w-2xl'}`}>
      <LyricBody
        showLyrics={showLyrics}
        currentTime={currentTime}
        getTime={getTime}
        offset={lyricOffset}
        onSeek={seek}
        animation={motionOff ? 'still' : lyricMotion}
        audio={audio}
        duration={duration}
        still={motionOff}
      />
    </div>
  )
  const optionRow = (
    <div className="flex items-center justify-center gap-2 flex-wrap">
      <div className="flex items-center gap-1 bg-white/10 rounded-full p-0.5">
        <button onClick={() => setView('art')} className={tabCls(view === 'art')}>Artwork</button>
        <button onClick={() => setView('lyrics')} className={tabCls(view === 'lyrics')}>Lyrics</button>
        <button onClick={onAmbient} className={tabCls(false)}>Ambient</button>
      </div>
      <Btn label="Shuffle" tone="onDark" active={shuffle} onClick={() => setShuffle(s => !s)}>
        <svg viewBox="0 0 24 24" className="w-5 h-5" fill="currentColor">{Icon.shuffle}</svg>
      </Btn>
      <Btn label={`Repeat: ${repeat}`} tone="onDark" active={repeat !== 'off'} onClick={cycleRepeat}>
        <svg viewBox="0 0 24 24" className="w-5 h-5" fill="currentColor">{repeat === 'one' ? Icon.repeatOne : Icon.repeat}</svg>
      </Btn>
      <button type="button" onClick={onToggleShader} aria-pressed={!!shader} className={`h-8 px-3 rounded-full text-xs font-medium transition-colors ${shader ? 'bg-white text-gray-900' : 'bg-white/10 text-white/70 hover:text-white'}`}>Shader</button>
      <div className="hidden sm:flex items-center gap-2">
        <Btn label={volume === 0 ? 'Unmute' : 'Mute'} tone="onDark" onClick={() => setVolume(volume === 0 ? 1 : 0)}>
          <svg viewBox="0 0 24 24" className="w-[18px] h-[18px]" fill="currentColor">{volume === 0 ? Icon.mute : Icon.volume}</svg>
        </Btn>
        <input
          type="range" min="0" max="1" step="0.01" value={volume}
          onChange={(e) => setVolume(parseFloat(e.target.value))}
          className="range-minimal range-on-dark w-28"
          aria-label="Volume"
        />
      </div>
    </div>
  )

  if (apple) {
    return (
      <div className="player-stage np-apple fixed inset-0 z-[60] flex flex-col overflow-hidden bg-black animate-fade-in text-white" style={coverWashStyle(wash)}>
        <PlayerBackdrop thumbnail={cover} wash={wash} shader={shader} audio={audio} playing={playing} blur={false} solid />
        <div className="relative z-10 flex items-center px-4 sm:px-6 pt-4 pb-2">
          <button onClick={onClose} aria-label="Close full screen player" title="Close (Esc)" className="w-10 h-10 rounded-full flex items-center justify-center text-white/80 hover:bg-white/10">
            <svg viewBox="0 0 24 24" className="w-6 h-6" fill="none" stroke="currentColor" strokeWidth="2"><path d="M6 9l6 6 6-6" strokeLinecap="round" strokeLinejoin="round" /></svg>
          </button>
          <div className="flex-1 text-center min-w-0 pr-10">
            <p className="text-[13px] font-semibold">Now Playing</p>
            <p className="text-[11px] text-white/60 truncate">{source?.title || current.artist || 'Music'}</p>
          </div>
        </div>
        <div className={`relative z-10 flex-1 min-h-0 flex flex-col items-center px-6 gap-4 w-full max-w-xl mx-auto ${view === 'lyrics' ? 'justify-start' : 'justify-center'}`}>
          {artBlock}
          <div className="w-full">
            <div className="flex items-start gap-3">
              <div className="min-w-0 flex-1 text-left">
                <p className="text-[22px] font-bold leading-tight truncate">{current.title}</p>
                <p className="text-sm text-white/70 truncate mt-0.5">{[current.artist || 'Unknown artist', source?.title].filter(Boolean).join(', ')}</p>
              </div>
              <button onClick={onDownload} aria-label="Download song" title="Download" className="w-10 h-10 rounded-full flex items-center justify-center text-white/80 hover:bg-white/10 shrink-0">
                <svg viewBox="0 0 24 24" className="w-5 h-5" fill="none" stroke="currentColor" strokeWidth="1.8"><path d="M12 4v10m0 0l-4-4m4 4l4-4M5 19h14" strokeLinecap="round" strokeLinejoin="round" /></svg>
              </button>
              <button onClick={onLike} aria-label={liked ? 'Remove from liked songs' : 'Like song'} title={liked ? 'Liked' : 'Like'} className={`w-10 h-10 rounded-full flex items-center justify-center shrink-0 hover:bg-white/10 ${liked ? 'text-rose-300' : 'text-white/80'}`}>
                <svg viewBox="0 0 24 24" className="w-5 h-5" fill={liked ? 'currentColor' : 'none'} stroke="currentColor" strokeWidth="1.8"><path d="M12 20s-7-4.4-7-9a4 4 0 017-2 4 4 0 017 2c0 4.6-7 9-7 9z" strokeLinecap="round" strokeLinejoin="round" /></svg>
              </button>
            </div>
            <div className="mt-4 flex items-center gap-3">
              <span className="text-[11px] tabular-nums text-white/70 w-10">{fmt(currentTime)}</span>
              <div
                className="relative flex-1 h-1.5 rounded-full bg-white/25 cursor-pointer"
                onClick={(e) => {
                  const rect = e.currentTarget.getBoundingClientRect()
                  if (duration) seek(((e.clientX - rect.left) / rect.width) * duration)
                }}
              >
                <div className="h-full rounded-full bg-white" style={{ width: `${pct}%` }} />
              </div>
              <span className="text-[11px] tabular-nums text-white/70 w-10 text-right">{fmt(duration)}</span>
            </div>
          </div>
        </div>
        {view === 'lyrics' && hasSynced && (
          <div className="relative z-10 flex flex-wrap items-center justify-center gap-x-4 gap-y-2 pb-1">
            <SyncControl offset={lyricOffset} onChange={setLyricOffset} ambient />
          </div>
        )}
        <div className="relative z-10 px-6 pb-7 pt-2 w-full max-w-xl mx-auto">
          <div className="flex items-center justify-center gap-10">
            <Btn label="Previous" tone="onDark" onClick={prev}>
              <svg viewBox="0 0 24 24" className="w-7 h-7" fill="currentColor">{Icon.prev}</svg>
            </Btn>
            <button onClick={toggle} aria-label={playing ? 'Pause' : 'Play'} className="apple-play">
              {loading ? (
                <svg viewBox="0 0 24 24" className="w-7 h-7 animate-spin" fill="none">
                  <circle cx="12" cy="12" r="9" stroke="currentColor" strokeWidth="3" opacity="0.3" />
                  <path d="M21 12a9 9 0 00-9-9" stroke="currentColor" strokeWidth="3" strokeLinecap="round" />
                </svg>
              ) : (
                <svg viewBox="0 0 24 24" className="w-8 h-8" fill="currentColor">{playing ? Icon.pause : Icon.play}</svg>
              )}
            </button>
            <Btn label="Next" tone="onDark" onClick={() => next(false)}>
              <svg viewBox="0 0 24 24" className="w-7 h-7" fill="currentColor">{Icon.next}</svg>
            </Btn>
          </div>
          <div className="mt-6">{optionRow}</div>
        </div>
      </div>
    )
  }

  return (
    <div className="player-stage fixed inset-0 z-[60] flex flex-col overflow-hidden bg-black animate-fade-in" style={coverWashStyle(wash)}>
      <PlayerBackdrop thumbnail={cover} wash={wash} shader={shader} audio={audio} playing={playing} blur={false} solid />

      {/* Top bar */}
      <div className="relative z-10 flex items-center justify-between px-4 sm:px-6 py-3">
        <span className="flex items-center gap-1.5 text-[11px] uppercase tracking-[0.22em] text-white/50">
          <svg viewBox="0 0 24 24" className="w-3.5 h-3.5" fill="currentColor"><path d="M12 3v10.55A4 4 0 1014 17V7h4V3h-6z" /></svg>
          Now playing
        </span>
        <div className="flex items-center gap-1">
          <button
            onClick={onAmbient}
            title="Ambient mode"
            aria-label="Ambient mode"
            className="flex items-center gap-1.5 h-9 px-3 rounded-full text-xs font-medium text-white/70 hover:text-white hover:bg-white/10 transition-colors"
          >
            <svg viewBox="0 0 24 24" className="w-4 h-4" fill="currentColor">
              <path d="M12 3l1.6 5.2L19 9.8l-4.3 3.1.9 5.1L12 15.3 8.4 18l.9-5.1L5 9.8l5.4-1.6L12 3z" />
            </svg>
            Ambient
          </button>
          <button
            onClick={onClose}
            aria-label="Close full screen player"
            title="Close (Esc)"
            className="flex items-center justify-center w-9 h-9 rounded-full text-white/80 hover:text-white hover:bg-white/10 transition-colors"
          >
            <svg viewBox="0 0 24 24" className="w-5 h-5" fill="none" stroke="currentColor" strokeWidth="2">
              <path d="M6 6l12 12M18 6L6 18" strokeLinecap="round" />
            </svg>
          </button>
        </div>
      </div>

      {/* Body: artwork or lyrics */}
      <div className="relative z-10 flex-1 min-h-0 flex flex-col items-center justify-center gap-5 px-5 sm:px-8 pb-1 w-full max-w-3xl mx-auto">
        {artBlock}

        <div className="text-center w-full max-w-xl">
          <p className="text-white font-bold text-lg sm:text-2xl truncate">{current.title}</p>
          <div className="mt-1 flex justify-center">
            <LikeButton videoId={current.videoId || current.id} className="text-white/80 hover:text-white" iconClass="w-5 h-5" />
          </div>
          <p className="text-white/60 text-sm truncate">
            {current.artist || 'Unknown artist'}{source?.title ? ` • ${source.title}` : ''}
          </p>
        </div>
      </div>

      {view === 'lyrics' && hasSynced && (
        <div className="relative z-10 flex flex-wrap items-center justify-center gap-x-4 gap-y-2 pb-1">
          <SyncControl offset={lyricOffset} onChange={setLyricOffset} ambient />
        </div>
      )}

      {/* Transport */}
      <div className="relative z-10 px-6 pb-6 pt-2 w-full max-w-3xl mx-auto">
        <div className="flex items-center gap-3">
          <span className="text-[11px] tabular-nums text-white/60 w-10 text-right">{fmt(currentTime)}</span>
          <div
            className="relative flex-1 h-1 rounded-full bg-white/15 cursor-pointer"
            onClick={(e) => {
              const rect = e.currentTarget.getBoundingClientRect()
              if (duration) seek(((e.clientX - rect.left) / rect.width) * duration)
            }}
          >
            <div className="h-full rounded-full bg-yt-red transition-[width] duration-150" style={{ width: `${pct}%` }} />
          </div>
          <span className="text-[11px] tabular-nums text-white/60 w-10">{fmt(duration)}</span>
        </div>

        <div className="mt-5 flex items-center justify-center gap-8">
          <Btn label="Previous" tone="onDark" onClick={prev}>
            <svg viewBox="0 0 24 24" className="w-6 h-6" fill="currentColor">{Icon.prev}</svg>
          </Btn>
          <button
            onClick={toggle}
            aria-label={playing ? 'Pause' : 'Play'}
            className="flex items-center justify-center w-16 h-16 rounded-full bg-white text-black shadow-xl hover:scale-105 active:scale-95 transition-transform"
          >
            {loading ? (
              <svg viewBox="0 0 24 24" className="w-7 h-7 animate-spin" fill="none">
                <circle cx="12" cy="12" r="9" stroke="currentColor" strokeWidth="3" opacity="0.3" />
                <path d="M21 12a9 9 0 00-9-9" stroke="currentColor" strokeWidth="3" strokeLinecap="round" />
              </svg>
            ) : (
              <svg viewBox="0 0 24 24" className="w-7 h-7" fill="currentColor">{playing ? Icon.pause : Icon.play}</svg>
            )}
          </button>
          <Btn label="Next" tone="onDark" onClick={() => next(false)}>
            <svg viewBox="0 0 24 24" className="w-6 h-6" fill="currentColor">{Icon.next}</svg>
          </Btn>
        </div>

        <div className="mt-5">{optionRow}</div>
      </div>
    </div>
  )
}

export default function MiniPlayer() {
  const { settings, updateSetting } = useSettings()
  const { startDownload } = useDownloads()
  const apple = settings.musicStyle === 'apple'
  const { liked: songIsLiked, toggle: toggleLike } = useLikedSongs()
  const lyricMotion = LYRIC_MOTIONS.some((item) => item.id === settings.lyricAnimation) ? settings.lyricAnimation : 'karaoke'
  const motionOff = !!settings.reduceMotion
  const playedMotion = motionOff ? 'still' : lyricMotion
  const setLyricMotion = (value) => updateSetting('lyricAnimation', value)
  const {
    current, source, playing, loading,
    currentTime, duration, volume, shuffle, repeat,
    toggle, next, prev, seek, setVolume, setShuffle, setRepeat, clear,
    getAudioTime, getAudioElement,
  } = useQueue()
  const shaderOn = settings.lyricShader !== false && !motionOff
  const audioEl = getAudioElement()
  const [view, setView] = useState('art') // 'art' | 'lyrics'
  const [ambient, setAmbient] = useState(false)
  const [full, setFull] = useState(false) // full-screen "Now playing" player
  const [coverWash, setCoverWash] = useState(null)
  const [lyrics, setLyrics] = useState(null) // { forId, loading, ok, text, reason, footer }
  const lyricsCache = useRef(new Map())

  // Lyric sync nudge (seconds) — how far to delay the lyrics relative to the
  // audio. Persisted so the user's calibration sticks across sessions.
  const [lyricOffset, setLyricOffset] = useState(() => {
    const v = parseFloat(localStorage.getItem('yt_lyric_offset') || '0')
    return Number.isFinite(v) ? v : 0
  })
  useEffect(() => {
    try { localStorage.setItem('yt_lyric_offset', String(lyricOffset)) } catch { /* ignore */ }
  }, [lyricOffset])

  const trackKey = current ? (current.videoId || current.localUrl || current.id || '') : ''

  // Fetch lyrics on demand (when the Lyrics tab or ambient mode is open),
  // cached per track so flipping back and forth never refetches.
  const localSong = !!(current && (current.filePath || current.localUrl))
  const lyricDur = Math.round(duration || 0)
  useEffect(() => {
    const id = trackKey
    // A saved song can show its sidecar before the audio element reports a length.
    // Streaming still waits for that length so the match lines up with the recording.
    if ((view !== 'lyrics' && !ambient && !full) || !id || (!localSong && lyricDur < 1)) return
    const cacheId = `${id}|${lyricDur}`
    const cached = lyricsCache.current.get(cacheId)
    if (cached) { setLyrics(cached); return }
    let alive = true
    setLyrics({ forId: id, loading: true })
    Promise.resolve(window.electronAPI?.ytMusicLyrics?.({
      videoId: current && current.videoId,
      filePath: current && current.filePath,
      title: current && current.title,
      artist: current && current.artist,
      album: (current && current.album) || '',
      duration: lyricDur >= 1 ? lyricDur : '',
    }))
      .then((r) => {
        const synced = (r && Array.isArray(r.synced) && r.synced.length) ? r.synced : null
        const ttml = (r && r.ttml) || ''
        const entry = {
          forId: id,
          loading: false,
          ok: !!(r && r.ok) || !!synced || !!ttml,
          text: (r && r.lyrics) || '',
          reason: (r && r.reason) || 'Lyrics unavailable',
          footer: (r && r.footer) || '',
          syncType: (r && r.syncType) || (synced || ttml ? 'line' : null),
          source: (r && r.source) || '',
          synced,
          ttml,
        }
        lyricsCache.current.set(cacheId, entry)
        if (alive) setLyrics(entry)
      })
      .catch(() => { if (alive) setLyrics({ forId: id, loading: false, ok: false, reason: 'Could not load lyrics', footer: '' }) })
    return () => { alive = false }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view, ambient, full, trackKey, lyricDur, localSong])

  useEffect(() => {
    const url = trackCover(current)
    if (!url || !window.electronAPI?.coverPalette) { setCoverWash(null); return }
    let alive = true
    window.electronAPI.coverPalette(url).then((palette) => {
      if (alive) setCoverWash(palette && palette.top ? palette : null)
    }).catch(() => { if (alive) setCoverWash(null) })
    return () => { alive = false }
  }, [current && current.thumbnail, current && current.videoId, current && current.filePath, current && current.localUrl])

  // ── Global keyboard shortcuts ──────────────────────────────────────────
  // The same keys the video player uses (YouTube's set: Space, k, j, l,
  // arrows, Home/End, digits, +/-) plus music-only ones (n/p, s, r, a, f).
  // They work anywhere in the app while a track is loaded — except when a
  // page-specific player (video, Shorts) has claimed the keyboard through
  // mediaFocus. Escape is handled first and unguarded so it always exits
  // ambient mode, even from a focused button.
  //
  // The handler lives in a ref so one listener registered at mount always
  // sees the latest state without re-registering on every render.
  const shortcutRef = useRef(() => {})
  shortcutRef.current = (e) => {
    if (e.key === 'Escape') {
      if (ambient) setAmbient(false)
      else if (full) setFull(false)
      return
    }
    // Leave app/browser combos (Ctrl+R, Ctrl+F, …) alone.
    if (e.ctrlKey || e.metaKey || e.altKey) return
    const t = e.target
    if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT' || t.isContentEditable)) return
    // A focused control handles its own keys (rows play themselves on Space).
    if (t && t.closest && t.closest('button, a, [role="button"], [role="switch"]')) return
    if (!current || currentMediaFocus() !== 'music') return

    const seekBy = (d) => {
      const target = getAudioTime() + d
      seek(duration > 0 ? Math.max(0, Math.min(duration, target)) : Math.max(0, target))
    }

    const k = e.key
    if (k === ' ') { e.preventDefault(); toggle(); return }
    if (k === 'f' || k === 'F') { setFull(v => !v); return }
    if (k === 'k' || k === 'K') { toggle(); return }
    if (k === 'j' || k === 'J') { seekBy(-10); return }
    if (k === 'l' || k === 'L') { seekBy(10); return }
    if (k === 'ArrowLeft') { e.preventDefault(); seekBy(-5); return }
    if (k === 'ArrowRight') { e.preventDefault(); seekBy(5); return }
    if (k === 'ArrowUp') { e.preventDefault(); setVolume(volume + 0.05); return }
    if (k === 'ArrowDown') { e.preventDefault(); setVolume(volume - 0.05); return }
    if (k === '+' || k === '=') { setVolume(volume + 0.05); return }
    if (k === '-' || k === '_') { setVolume(volume - 0.05); return }
    if (k === 'm' || k === 'M') { setVolume(volume === 0 ? 1 : 0); return }
    if (k === 'Home') { e.preventDefault(); seek(0); return }
    if (k === 'End') { e.preventDefault(); if (duration > 0) seek(duration); return }
    if (/^[0-9]$/.test(k)) { if (duration > 0) seek((parseInt(k, 10) / 10) * duration); return }
    if (k === 'n' || k === 'N') { next(false); return }
    if (k === 'p' || k === 'P') { prev(); return }
    if (k === 's' || k === 'S') { setShuffle(v => !v); return }
    if (k === 'r' || k === 'R') { setRepeat(repeat === 'off' ? 'all' : repeat === 'all' ? 'one' : 'off'); return }
    if (k === 'a' || k === 'A') { setAmbient(v => !v); return }
  }
  useEffect(() => {
    const release = pushMediaFocus('music')
    const onKey = (e) => shortcutRef.current(e)
    window.addEventListener('keydown', onKey)
    return () => { window.removeEventListener('keydown', onKey); release() }
  }, [])

  if (!current) return null

  const cover = trackCover(current)
  const pct = duration ? (currentTime / duration) * 100 : 0
  const barTheme = songBarVars(coverWash)
  const cycleRepeat = () => setRepeat(repeat === 'off' ? 'all' : repeat === 'all' ? 'one' : 'off')
  const showLyrics = lyrics && lyrics.forId === trackKey ? lyrics : null
  const hasSynced = !!(showLyrics && showLyrics.ok && ((showLyrics.synced && showLyrics.synced.length) || showLyrics.ttml))

  return (
    <>
      {/* Ambient mode: lyrics over an opaque cover shader. */}
      {ambient && (
        <div className="ambient-stage fixed inset-0 z-[70] flex flex-col overflow-hidden bg-black animate-fade-in">
          <PlayerBackdrop thumbnail={cover} wash={coverWash} shader={!!cover} audio={audioEl} playing={playing} blur={false} solid />

          {/* Top bar */}
          <div className="relative z-10 flex items-center justify-between px-4 sm:px-6 py-3">
            <span className="flex items-center gap-1.5 text-[11px] uppercase tracking-[0.22em] text-white/50">
              <svg viewBox="0 0 24 24" className="w-3.5 h-3.5" fill="currentColor">
                <path d="M12 3l1.6 5.2L19 9.8l-4.3 3.1.9 5.1L12 15.3 8.4 18l.9-5.1L5 9.8l5.4-1.6L12 3z" />
              </svg>
              Ambient
            </span>
            <button
              onClick={() => setAmbient(false)}
              aria-label="Exit ambient mode"
              className="flex items-center justify-center w-9 h-9 rounded-full text-white/80 hover:text-white hover:bg-white/10 transition-colors"
            >
              <svg viewBox="0 0 24 24" className="w-5 h-5" fill="none" stroke="currentColor" strokeWidth="2">
                <path d="M6 6l12 12M18 6L6 18" strokeLinecap="round" />
              </svg>
            </button>
          </div>

          {/* Body: cover art + lyrics */}
          <div className="relative z-10 flex-1 min-h-0 flex flex-col md:flex-row items-center justify-center gap-6 md:gap-14 px-5 sm:px-8 md:px-16 pb-2 w-full max-w-6xl mx-auto">
            <div className="shrink-0 flex flex-col items-center gap-4">
              <StillCover
                src={cover}
                className={`ambient-img rounded-2xl object-cover shadow-2xl transition-transform duration-700 ease-out ${playing ? 'scale-100' : 'scale-95 opacity-90'} w-32 h-32 sm:w-48 sm:h-48 md:w-72 md:h-72`}
              />
              <div className="text-center max-w-[16rem] md:max-w-[18rem]">
                <p className="text-white font-semibold text-base md:text-lg truncate">{current.title}</p>
                <p className="text-white/60 text-sm truncate">{current.artist || 'Unknown artist'}</p>
              </div>
            </div>

            <div className="flex-1 min-h-0 w-full h-full max-w-2xl overflow-hidden">
              <LyricBody
                showLyrics={showLyrics}
                currentTime={currentTime}
                getTime={getAudioTime}
                offset={lyricOffset}
                onSeek={seek}
                animation={playedMotion}
                audio={audioEl}
                duration={duration}
                still={motionOff}
              />
            </div>
          </div>

          {hasSynced && (
            <div className="relative z-10 flex flex-wrap items-center justify-center gap-x-4 gap-y-2 pb-1">
              <SyncControl offset={lyricOffset} onChange={setLyricOffset} ambient />
            </div>
          )}

          {/* Bottom transport */}
          <div className="relative z-10 px-6 pb-6 pt-2 w-full max-w-3xl mx-auto">
            <div className="flex items-center gap-3">
              <span className="text-[11px] tabular-nums text-white/60 w-10 text-right">{fmt(currentTime)}</span>
              <div
                className="relative flex-1 h-1 rounded-full bg-white/15 cursor-pointer"
                onClick={(e) => {
                  const rect = e.currentTarget.getBoundingClientRect()
                  if (duration) seek(((e.clientX - rect.left) / rect.width) * duration)
                }}
              >
                <div className={`h-full rounded-full transition-[width] duration-150 ${apple ? 'bg-white' : 'bg-yt-red'}`} style={{ width: `${pct}%` }} />
              </div>
              <span className="text-[11px] tabular-nums text-white/60 w-10">{fmt(duration)}</span>
            </div>
            <div className="mt-4 flex items-center justify-center gap-5 sm:gap-7">
              <Btn label="Shuffle" tone="onDark" active={shuffle} onClick={() => setShuffle(s => !s)}>
                <svg viewBox="0 0 24 24" className="w-5 h-5" fill="currentColor">{Icon.shuffle}</svg>
              </Btn>
              <Btn label="Previous" tone="onDark" onClick={prev}>
                <svg viewBox="0 0 24 24" className="w-6 h-6" fill="currentColor">{Icon.prev}</svg>
              </Btn>
              <button
                onClick={toggle}
                aria-label={playing ? 'Pause' : 'Play'}
                className="flex items-center justify-center w-14 h-14 rounded-full bg-white text-black hover:scale-105 active:scale-95 transition-transform"
              >
                {loading ? (
                  <svg viewBox="0 0 24 24" className="w-6 h-6 animate-spin" fill="none">
                    <circle cx="12" cy="12" r="9" stroke="currentColor" strokeWidth="3" opacity="0.3" />
                    <path d="M21 12a9 9 0 00-9-9" stroke="currentColor" strokeWidth="3" strokeLinecap="round" />
                  </svg>
                ) : (
                  <svg viewBox="0 0 24 24" className="w-6 h-6" fill="currentColor">{playing ? Icon.pause : Icon.play}</svg>
                )}
              </button>
              <Btn label="Next" tone="onDark" onClick={() => next(false)}>
                <svg viewBox="0 0 24 24" className="w-6 h-6" fill="currentColor">{Icon.next}</svg>
              </Btn>
              <Btn label={`Repeat: ${repeat}`} tone="onDark" active={repeat !== 'off'} onClick={cycleRepeat}>
                <svg viewBox="0 0 24 24" className="w-5 h-5" fill="currentColor">{repeat === 'one' ? Icon.repeatOne : Icon.repeat}</svg>
              </Btn>
            </div>
          </div>
        </div>
      )}

      {full && !ambient && (
        <FullPlayer
          current={current}
          source={source}
          playing={playing}
          loading={loading}
          currentTime={currentTime}
          duration={duration}
          volume={volume}
          shuffle={shuffle}
          repeat={repeat}
          toggle={toggle}
          next={next}
          prev={prev}
          seek={seek}
          setVolume={setVolume}
          setShuffle={setShuffle}
          cycleRepeat={cycleRepeat}
          view={view}
          setView={setView}
          onClose={() => setFull(false)}
          onAmbient={() => setAmbient(true)}
          showLyrics={showLyrics}
          hasSynced={hasSynced}
          getTime={getAudioTime}
          lyricOffset={lyricOffset}
          setLyricOffset={setLyricOffset}
          lyricMotion={lyricMotion}
          setLyricMotion={setLyricMotion}
          motionOff={motionOff}
          apple={apple}
          liked={!!(current && songIsLiked(current.videoId || current.id))}
          onLike={() => {
            const id = current && (current.videoId || current.id)
            if (id) toggleLike(id)
          }}
          wash={coverWash}
          shader={shaderOn}
          audio={audioEl}
          onToggleShader={() => updateSetting('lyricShader', !shaderOn)}
          cover={cover}
          onDownload={() => {
            const id = current && (current.videoId || current.id)
            if (!id) return
            startDownload({
              videoId: id,
              quality: 'audio',
              format: 'mp3',
              title: current.title,
              artist: current.artist || '',
              album: current.album || '',
              duration: duration ? String(Math.round(duration)) : '',
              thumbnail: cover || current.thumbnail,
              audio: true,
            })
          }}
        />
      )}

      {settings.playerBar === 'full' ? (
      <div className={`miniplayer-full fixed bottom-0 left-0 right-0 z-40 flex h-16 items-center gap-3 overflow-hidden px-3 animate-fade-in-up ${barTheme ? 'miniplayer-themed' : ''}`} style={barTheme}>
        <SongWash src={cover} />
        <div
          className="absolute top-0 left-0 right-0 h-1 cursor-pointer bg-black/5 dark:bg-white/5"
          onClick={(e) => {
            const rect = e.currentTarget.getBoundingClientRect()
            if (duration) seek(((e.clientX - rect.left) / rect.width) * duration)
          }}
        >
          <div className={`song-progress h-full ${apple ? 'bg-white' : 'bg-yt-red'}`} style={{ width: `${pct}%` }} />
        </div>
        <button
          type="button"
          onClick={() => setFull(true)}
          aria-label="Open full screen player"
          title="Full screen"
          className="shrink-0"
        >
          <CoverArt src={cover} className="h-11 w-11 rounded-lg" />
        </button>
        <div className="min-w-0 w-[28%] sm:w-[22%]">
          <p className="text-sm font-medium truncate">{current.title}</p>
          <p className="text-xs text-gray-500 dark:text-gray-400 truncate">{current.artist || 'Unknown artist'}</p>
        </div>
        <LikeButton videoId={current.videoId || current.id} />
        <div className="flex items-center gap-0.5">
          <Btn label="Shuffle" active={shuffle} onClick={() => setShuffle(s => !s)}>
            <svg viewBox="0 0 24 24" className="w-[18px] h-[18px]" fill="currentColor">{Icon.shuffle}</svg>
          </Btn>
          <Btn label="Previous" onClick={prev}>
            <svg viewBox="0 0 24 24" className="w-5 h-5" fill="currentColor">{Icon.prev}</svg>
          </Btn>
          <button
            onClick={toggle}
            aria-label={playing ? 'Pause' : 'Play'}
            className={`flex items-center justify-center w-9 h-9 rounded-full transition-transform hover:scale-105 active:scale-95 ${apple ? 'bg-white text-black' : 'bg-yt-red text-white hover:bg-yt-red-hover'}`}
          >
            {loading ? (
              <svg viewBox="0 0 24 24" className="w-5 h-5 animate-spin" fill="none">
                <circle cx="12" cy="12" r="9" stroke="currentColor" strokeWidth="3" opacity="0.3" />
                <path d="M21 12a9 9 0 00-9-9" stroke="currentColor" strokeWidth="3" strokeLinecap="round" />
              </svg>
            ) : (
              <svg viewBox="0 0 24 24" className="w-5 h-5" fill="currentColor">{playing ? Icon.pause : Icon.play}</svg>
            )}
          </button>
          <Btn label="Next" onClick={() => next(false)}>
            <svg viewBox="0 0 24 24" className="w-5 h-5" fill="currentColor">{Icon.next}</svg>
          </Btn>
          <Btn label={`Repeat: ${repeat}`} active={repeat !== 'off'} onClick={cycleRepeat}>
            <svg viewBox="0 0 24 24" className="w-[18px] h-[18px]" fill="currentColor">{repeat === 'one' ? Icon.repeatOne : Icon.repeat}</svg>
          </Btn>
        </div>
        <div className="ml-auto hidden md:flex items-center gap-3">
          <span className="text-xs tabular-nums text-gray-500 dark:text-gray-400">{fmt(currentTime)} / {fmt(duration)}</span>
          <Btn label={volume === 0 ? 'Unmute' : 'Mute'} onClick={() => setVolume(volume === 0 ? 1 : 0)}>
            <svg viewBox="0 0 24 24" className="w-[18px] h-[18px]" fill="currentColor">{volume === 0 ? Icon.mute : Icon.volume}</svg>
          </Btn>
          <input
            type="range" min="0" max="1" step="0.01" value={volume}
            onChange={(e) => setVolume(parseFloat(e.target.value))}
            className="range-minimal w-20"
            aria-label="Volume"
          />
        </div>
        <Btn label="Close player" onClick={clear}>
          <svg viewBox="0 0 24 24" className="w-[18px] h-[18px]" fill="none" stroke="currentColor" strokeWidth="2">
            <path d="M6 6l12 12M18 6L6 18" strokeLinecap="round" />
          </svg>
        </Btn>
      </div>
      ) : (
      <div className={`fixed bottom-4 z-40 flex justify-center pointer-events-none animate-fade-in-up right-0 ${settings.navPosition === 'top' ? 'inset-x-0' : ''}`} style={settings.navPosition === 'top' ? undefined : { left: 'var(--sidebar-w)', transition: 'left 220ms cubic-bezier(0.16, 1, 0.3, 1)' }}>
      <div className="relative mx-4 w-full max-w-3xl">
      {barTheme ? <span className="song-glow" style={barTheme} aria-hidden="true" /> : null}
      <div className={`miniplayer pointer-events-auto relative z-[1] flex h-14 w-full items-center gap-1 overflow-hidden rounded-full px-2 ${barTheme ? 'miniplayer-themed' : ''}`} style={barTheme}>
        <SongWash src={cover} />

        <div
          className="absolute bottom-0 left-8 right-8 h-3 cursor-pointer"
          onClick={(e) => {
            const rect = e.currentTarget.getBoundingClientRect()
            if (duration) seek(((e.clientX - rect.left) / rect.width) * duration)
          }}
          aria-hidden
        >
          <div className="absolute bottom-1.5 left-0 right-0 h-[3px] rounded-full bg-black/10 dark:bg-white/15">
            <div className={`song-progress h-full rounded-full ${apple ? 'bg-white' : 'bg-yt-red'}`} style={{ width: `${pct}%` }} />
          </div>
        </div>

        <Btn label="Close player" onClick={clear}>
          <svg viewBox="0 0 24 24" className="w-[18px] h-[18px]" fill="none" stroke="currentColor" strokeWidth="2">
            <path d="M6 6l12 12M18 6L6 18" strokeLinecap="round" />
          </svg>
        </Btn>
        <Btn label="Previous" onClick={prev}>
          <svg viewBox="0 0 24 24" className="w-5 h-5" fill="currentColor">{Icon.prev}</svg>
        </Btn>
        <button
          onClick={toggle}
          aria-label={playing ? 'Pause' : 'Play'}
          className={`flex items-center justify-center w-9 h-9 rounded-full transition-transform hover:scale-105 active:scale-95 shrink-0 ${apple ? 'bg-white text-black' : 'bg-yt-red text-white hover:bg-yt-red-hover'}`}
        >
          {loading ? (
            <svg viewBox="0 0 24 24" className="w-5 h-5 animate-spin" fill="none">
              <circle cx="12" cy="12" r="9" stroke="currentColor" strokeWidth="3" opacity="0.3" />
              <path d="M21 12a9 9 0 00-9-9" stroke="currentColor" strokeWidth="3" strokeLinecap="round" />
            </svg>
          ) : (
            <svg viewBox="0 0 24 24" className="w-5 h-5" fill="currentColor">{playing ? Icon.pause : Icon.play}</svg>
          )}
        </button>
        <Btn label="Next" onClick={() => next(false)}>
          <svg viewBox="0 0 24 24" className="w-5 h-5" fill="currentColor">{Icon.next}</svg>
        </Btn>

        <button
          type="button"
          onClick={() => setFull(true)}
          aria-label="Open full screen player"
          title="Full screen"
          className="flex items-center gap-2.5 min-w-0 flex-1 px-2 text-left"
        >
          <CoverArt src={cover} className="h-9 w-9 rounded-md" />
          <span className="min-w-0">
            <span className="block text-sm font-medium truncate">{current.title}</span>
            <span className="block text-xs text-gray-500 dark:text-gray-400 truncate">{current.artist || 'Unknown artist'}</span>
          </span>
        </button>

        <LikeButton videoId={current.videoId || current.id} />
        <Btn label="Shuffle" active={shuffle} onClick={() => setShuffle(s => !s)} className="hidden sm:flex">
          <svg viewBox="0 0 24 24" className="w-[18px] h-[18px]" fill="currentColor">{Icon.shuffle}</svg>
        </Btn>
        <Btn label={`Repeat: ${repeat}`} active={repeat !== 'off'} onClick={cycleRepeat} className="hidden sm:flex">
          <svg viewBox="0 0 24 24" className="w-[18px] h-[18px]" fill="currentColor">{repeat === 'one' ? Icon.repeatOne : Icon.repeat}</svg>
        </Btn>
        <div className="hidden md:flex items-center">
          <Btn label={volume === 0 ? 'Unmute' : 'Mute'} onClick={() => setVolume(volume === 0 ? 1 : 0)}>
            <svg viewBox="0 0 24 24" className="w-[18px] h-[18px]" fill="currentColor">{volume === 0 ? Icon.mute : Icon.volume}</svg>
          </Btn>
          <input
            type="range" min="0" max="1" step="0.01" value={volume}
            onChange={(e) => setVolume(parseFloat(e.target.value))}
            className="range-minimal w-16"
            aria-label="Volume"
          />
        </div>
      </div>
      </div>
      </div>
      )}
    </>
  )
}
