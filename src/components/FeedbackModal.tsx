import { useEffect, useState } from 'react'
import {
  Check,
  CheckCircle2,
  Copy,
  Download,
  ExternalLink,
  Mail,
  MessageSquarePlus,
  Send,
  ShieldCheck,
  X,
} from 'lucide-react'
import type { LandingRoute } from './SiteHeader'

interface FeedbackModalProps {
  open: boolean
  activeRoute: LandingRoute
  onClose: () => void
}

const WEB_SYMPTOMS = [
  {
    id: 'installer',
    title: "Installer wouldn't open or finish setup",
    hint: 'Gatekeeper, SmartScreen, .exe, .dmg, or folder permissions',
  },
  {
    id: 'search_miss',
    title: 'Search missed a file or showed wrong match',
    hint: 'PDF, Excel cell, receipt photo, or keyword query',
  },
  {
    id: 'voice',
    title: 'Voice heard the wrong words or stopped early',
    hint: 'Microphone pickup, background noise, or sluggish transcript',
  },
  {
    id: 'handoff',
    title: "Paste or drag didn't drop into my app",
    hint: 'Browser upload form, Gmail, Slack, or File Picker',
  },
  {
    id: 'website',
    title: 'Website link, download, or page felt broken',
    hint: 'Mobile layout, video demo, or broken file download',
  },
  {
    id: 'idea',
    title: 'Feature idea or general feedback',
    hint: 'Tell us what would save you more time every day',
  },
] as const

function detectFriendlyOs(): 'macos' | 'windows' | 'linux' | 'other' {
  if (typeof navigator === 'undefined') return 'macos'
  const ua = `${navigator.platform ?? ''} ${navigator.userAgent ?? ''}`.toLowerCase()
  if (ua.includes('mac')) return 'macos'
  if (ua.includes('win')) return 'windows'
  if (ua.includes('linux') && !ua.includes('android')) return 'linux'
  return 'other'
}

export function FeedbackModal({ open, activeRoute, onClose }: FeedbackModalProps) {
  const [symptomId, setSymptomId] = useState<string>('search_miss')
  const [platformLabel, setPlatformLabel] = useState<'macos' | 'windows' | 'linux' | 'other'>(() =>
    detectFriendlyOs(),
  )
  const [note, setNote] = useState('')
  const [copied, setCopied] = useState(false)
  const [submitting, setSubmitting] = useState(false)
  const [submitResult, setSubmitResult] = useState<{ ok: boolean; message: string } | null>(null)

  useEffect(() => {
    if (!open) return
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [open, onClose])

  if (!open) return null

  const activeSymptom = WEB_SYMPTOMS.find((s) => s.id === symptomId) ?? WEB_SYMPTOMS[0]

  const buildReportBody = () =>
    [
      '## What Happened',
      `Category: ${activeSymptom.title}`,
      '',
      '## What I Was Trying to Do',
      note.trim() || '(No extra note entered)',
      '',
      '## Safe Environment Context (Zero personal files or queries included)',
      `- Platform: ${platformLabel}`,
      `- Reported from page: /${activeRoute === 'home' ? '' : activeRoute}`,
      `- Viewport: ${typeof window !== 'undefined' ? `${window.innerWidth}x${window.innerHeight}` : 'unknown'}`,
    ].join('\n')

  const copyReport = async () => {
    await navigator.clipboard.writeText(buildReportBody())
    setCopied(true)
    window.setTimeout(() => setCopied(false), 1800)
  }

  const sendFeedbackNow = async () => {
    setSubmitting(true)
    setSubmitResult(null)
    try {
      const resp = await fetch('/api/feedback', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          source: 'website',
          symptomId,
          categoryLabel: activeSymptom.title,
          note: note.trim(),
          platform: platformLabel,
          appVersion: 'web',
          page: `/${activeRoute === 'home' ? '' : activeRoute}`,
          safeDiagnostics: {
            viewport: typeof window !== 'undefined' ? `${window.innerWidth}x${window.innerHeight}` : 'unknown',
          },
        }),
      })
      const data = (await resp.json()) as { ok?: boolean; message?: string; error?: string }
      if (!resp.ok || !data.ok) {
        throw new Error(data.error || 'Could not submit right now.')
      }
      setSubmitResult({
        ok: true,
        message: data.message || 'Received cleanly. Zero personal files were shared.',
      })
      setNote('')
    } catch (err) {
      setSubmitResult({
        ok: false,
        message: err instanceof Error ? err.message : 'Unable to send online — copy or email below.',
      })
    } finally {
      setSubmitting(false)
    }
  }

  const githubUrl = `https://github.com/Practical-APM/filo/issues/new?title=${encodeURIComponent(
    `[Feedback] ${activeSymptom.title}`,
  )}&body=${encodeURIComponent(buildReportBody())}`

  const mailtoUrl = `mailto:duskiflake@gmail.com?subject=${encodeURIComponent(
    `Fi/o Feedback — ${activeSymptom.title}`,
  )}&body=${encodeURIComponent(buildReportBody())}`

  const downloadJson = () => {
    const payload = {
      generatedAtUtc: new Date().toISOString(),
      category: activeSymptom.title,
      note: note.trim(),
      platform: platformLabel,
      page: activeRoute,
      privacyGuarantee: 'Zero personal files, queries, or IP addresses stored.',
    }
    const blob = new Blob([JSON.stringify(payload, null, 2)], { type: 'application/json' })
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `filo-feedback-${Date.now()}.json`
    a.click()
    URL.revokeObjectURL(url)
  }

  return (
    <div
      data-testid="feedback-modal-backdrop"
      className="fixed inset-0 z-50 flex items-center justify-center bg-[#141413]/40 p-4 backdrop-blur-xs"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose()
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="feedback-modal-title"
        data-testid="feedback-modal"
        className="max-h-[90vh] w-full max-w-[640px] overflow-y-auto rounded-[22px] border border-[rgba(20,20,19,0.1)] bg-[#FAF8F5] p-6 text-left shadow-[0_28px_80px_rgba(20,20,19,0.22)] sm:p-8"
      >
        <div className="flex items-start justify-between gap-4">
          <div>
            <div className="inline-flex items-center gap-1.5 text-[11.5px] font-semibold uppercase tracking-[0.1em] text-[#1D4ED8]">
              <MessageSquarePlus className="h-3.5 w-3.5" />
              <span>Quick Feedback · No Account Required</span>
            </div>
            <h2
              id="feedback-modal-title"
              className="font-editorial mt-1 text-[28px] leading-[1.1] font-normal text-[#141413] sm:text-[32px]"
            >
              Something feel off? <em className="italic text-[#1D4ED8]">Tell us simply.</em>
            </h2>
          </div>
          <button
            type="button"
            aria-label="Close feedback dialog"
            data-testid="feedback-modal-close"
            onClick={onClose}
            className="rounded-full border border-[rgba(20,20,19,0.1)] bg-white p-2 text-[#57534E] hover:text-[#141413]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="mt-5 grid gap-2 sm:grid-cols-2">
          {WEB_SYMPTOMS.map((item) => {
            const active = symptomId === item.id
            return (
              <button
                key={item.id}
                type="button"
                data-testid={`web-symptom-${item.id}`}
                onClick={() => setSymptomId(item.id)}
                className={`rounded-[12px] border p-3 text-left transition ${
                  active
                    ? 'border-[#1D4ED8] bg-[#EFF6FF]/85'
                    : 'border-[rgba(20,20,19,0.09)] bg-white hover:border-[rgba(20,20,19,0.22)]'
                }`}
              >
                <div className="text-[13px] font-medium text-[#141413]">{item.title}</div>
                <div className="mt-0.5 text-[11.5px] text-[#78716C]">{item.hint}</div>
              </button>
            )
          })}
        </div>

        <div className="mt-4 grid gap-3 sm:grid-cols-12">
          <div className="sm:col-span-4">
            <label
              htmlFor="web-feedback-platform"
              className="block text-[12px] font-medium text-[#57534E]"
            >
              Your computer
            </label>
            <select
              id="web-feedback-platform"
              value={platformLabel}
              onChange={(e) =>
                setPlatformLabel(e.target.value as 'macos' | 'windows' | 'linux' | 'other')
              }
              className="mt-1.5 w-full rounded-[10px] border border-[rgba(20,20,19,0.12)] bg-white px-3 py-2 text-[13px] text-[#141413]"
            >
              <option value="macos">macOS</option>
              <option value="windows">Windows</option>
              <option value="linux">Linux</option>
              <option value="other">Other / Mobile</option>
            </select>
          </div>
          <div className="sm:col-span-8">
            <label htmlFor="web-feedback-note" className="block text-[12px] font-medium text-[#57534E]">
              What happened? (one plain sentence is plenty)
            </label>
            <textarea
              id="web-feedback-note"
              data-testid="web-feedback-note"
              rows={2}
              value={note}
              onChange={(e) => setNote(e.target.value)}
              placeholder="Example: Clicked Windows download and wanted the direct .exe installer."
              className="mt-1.5 w-full rounded-[10px] border border-[rgba(20,20,19,0.12)] bg-white px-3 py-2 text-[13px] text-[#141413] placeholder:text-[#8C877E] focus:border-[#1D4ED8] focus:outline-none"
            />
          </div>
        </div>

        <div className="mt-3 flex items-center gap-2 rounded-[10px] bg-[#EEF5F0]/80 px-3.5 py-2 text-[12px] text-[#15803D]">
          <ShieldCheck className="h-4 w-4 shrink-0" />
          <span>Safe by design: shares only what you type above—never your personal files.</span>
        </div>

        {submitResult && (
          <div
            data-testid="web-feedback-status"
            className={`mt-3 flex items-center gap-2 rounded-[10px] border px-3.5 py-2.5 text-[12.5px] ${
              submitResult.ok
                ? 'border-[#15803D]/25 bg-[#EEF5F0] text-[#15803D]'
                : 'border-[#B45309]/25 bg-[#FEF6E8] text-[#B45309]'
            }`}
          >
            {submitResult.ok && <CheckCircle2 className="h-4 w-4 shrink-0" />}
            <span>{submitResult.message}</span>
          </div>
        )}

        <div className="mt-5 flex flex-wrap items-center gap-2.5">
          <button
            type="button"
            disabled={submitting}
            data-testid="web-feedback-submit"
            onClick={() => void sendFeedbackNow()}
            className="inline-flex items-center gap-1.5 rounded-full bg-[#1D4ED8] px-4 py-2 text-[13px] font-medium text-white shadow-[0_6px_16px_rgba(29,78,216,0.22)] hover:bg-[#1E40AF] disabled:opacity-55"
          >
            <Send className="h-3.5 w-3.5" />
            {submitting ? 'Sending…' : 'Send Feedback Now'}
          </button>
          <a
            href={githubUrl}
            target="_blank"
            rel="noreferrer"
            data-testid="web-feedback-github"
            className="inline-flex items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-4 py-2 text-[13px] font-medium text-[#141413] hover:bg-[#F5F2EC]"
          >
            <ExternalLink className="h-3.5 w-3.5" />
            GitHub
          </a>
          <a
            href={mailtoUrl}
            data-testid="web-feedback-email"
            className="inline-flex items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-4 py-2 text-[13px] font-medium text-[#141413] hover:bg-[#F5F2EC]"
          >
            <Mail className="h-3.5 w-3.5" />
            Email App
          </a>
          <button
            type="button"
            data-testid="web-feedback-copy"
            onClick={() => void copyReport()}
            className="inline-flex items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3.5 py-2 text-[12.5px] font-medium text-[#141413] hover:bg-[#F5F2EC]"
          >
            {copied ? (
              <Check className="h-3.5 w-3.5 text-[#15803D]" />
            ) : (
              <Copy className="h-3.5 w-3.5" />
            )}
            {copied ? 'Copied' : 'Copy'}
          </button>
          <button
            type="button"
            onClick={downloadJson}
            className="inline-flex items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3.5 py-2 text-[12.5px] font-medium text-[#57534E] hover:text-[#141413]"
          >
            <Download className="h-3.5 w-3.5" />
            .json
          </button>
        </div>
      </div>
    </div>
  )
}
