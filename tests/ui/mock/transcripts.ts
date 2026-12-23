import type { Meeting, ReviewReason, Segment, Speaker, Transcript } from "@/types";

interface Line {
  speaker: number | null;
  text: string;
  language?: string;
  review?: ReviewReason[];
  edited?: boolean;
}

const LINES: Line[] = [
  { speaker: 0, text: "Good morning, everyone. Let's go through the vendor list and close the open points from last week." },
  { speaker: 1, text: "Sure. Three vendors have sent their security questionnaires. The fourth one asked for two more days." },
  { speaker: 2, text: "மூன்றாவது விற்பனையாளரின் ஆவணங்கள் இன்னும் முழுமையாக இல்லை. அவர்களிடம் தணிக்கை அறிக்கையை மீண்டும் கேட்டிருக்கிறேன், நாளை மாலைக்குள் அனுப்புவதாகச் சொன்னார்கள்.", language: "ta" },
  { speaker: 0, text: "Thanks. Can we start the contract review while we wait for that report?" },
  { speaker: null, text: "We can, but only for the first two.", review: ["uncertain_speaker"] },
  { speaker: 3, text: "अनुबंध की समीक्षा शुरू कर सकते हैं, लेकिन डेटा सुरक्षा वाले हिस्से पर कानूनी टीम की मंज़ूरी ज़रूरी होगी। मैं आज दोपहर तक उन्हें मसौदा भेज दूँगा।", language: "hi" },
  { speaker: 1, text: "Agreed. I also want to raise the retention clause. The draft says ninety days, and our policy is thirty. We should not sign until that is corrected, because changing it later means a new round of approvals on both sides and we lose most of the quarter.", edited: true },
  { speaker: 0, text: "Yes, that has to change before anything else.", review: ["overlap"] },
  { speaker: 2, text: "I'll mark it in the draft and share the vendor's reply here.", review: ["overlap", "low_confidence"] },
  { speaker: 3, text: "One more thing. The onboarding portal was down for an hour yesterday.", review: ["possible_duplicate"] },
  { speaker: 1, text: "It's back. The team is writing up what happened.", review: ["audio_gap"] },
  { speaker: 0, text: "Let's check the numbers for March again before we send them.", review: ["manual"] },
];

const NAMES = ["Priya Raman", "Speaker 2", "Karthik S", "Speaker 4", "Meera", "Speaker 6", "Arjun", "Speaker 8", "Fatima Sheikh"];

function makeSegments(meeting: Meeting, count: number, speakers: number): Segment[] {
  const step = Math.max(2500, Math.floor(meeting.durationMs / count));
  return Array.from({ length: count }, (_, i) => {
    const line = LINES[i % LINES.length] as Line;
    // Later rounds use the other speakers too, and are flagged less often.
    const round = Math.floor(i / LINES.length);
    const speaker = line.speaker === null ? null : (line.speaker + round) % speakers;
    const speakerId = speaker === null ? null : `${meeting.id}-s${speaker}`;
    return {
      id: `${meeting.id}-g${i}`,
      trackIndex: i % meeting.trackCount,
      startMs: i * step + 1200,
      endMs: i * step + Math.min(step, 6000),
      speakerId,
      originalSpeakerId: speakerId,
      text: line.text,
      edited: line.edited ?? false,
      language: line.language ?? "en",
      review: round % 4 === 0 ? [...(line.review ?? [])] : [],
    };
  });
}

/** Counts are derived, as the store does after each edit. */
export function recount(transcript: Transcript): Transcript {
  for (const speaker of transcript.speakers) {
    const own = transcript.segments.filter((s) => s.speakerId === speaker.id);
    speaker.segmentCount = own.length;
    speaker.speechMs = own.reduce((total, s) => total + s.endMs - s.startMs, 0);
  }
  transcript.meeting.speakerCount = transcript.speakers.length;
  return transcript;
}

const LENGTHS: Record<string, number> = { "m-review": 60, "m-long": 5000, "m-ready": 24, "m-done": 36, "m-stuck": 18 };

export function makeTranscript(meeting: Meeting): Transcript {
  const speakers = Array.from({ length: meeting.speakerCount }, (_, i): Speaker => {
    const name = NAMES[i] ?? `Speaker ${i + 1}`;
    return {
      id: `${meeting.id}-s${i}`,
      name,
      renamed: !name.startsWith("Speaker"),
      color: i,
      segmentCount: 0,
      speechMs: 0,
    };
  });
  return recount({
    meeting,
    tracks: Array.from({ length: meeting.trackCount }, (_, index) => ({
      id: `${meeting.id}-t${index}`,
      index,
      label: index ? "USB audio interface" : "MacBook Pro Microphone",
      participant: null,
    })),
    speakers,
    segments: makeSegments(meeting, LENGTHS[meeting.id] ?? 0, Math.max(1, speakers.length)),
    canUndo: false,
  });
}
