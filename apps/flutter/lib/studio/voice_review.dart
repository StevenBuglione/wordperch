const voiceFollowUp = 'Where is the bridge on the map?';
const voiceReview = [
  (
    'quiet',
    'Choose text-only replies',
    'Text only',
    'Spoken answers',
    'before:talk',
  ),
  (
    'interrupt',
    'Start and interrupt a simulated question',
    '@stopVoice',
    'Speak',
    'before:talk',
  ),
  (
    'aloud',
    'Turn spoken replies back on',
    'Spoken answers',
    'Text only',
    'before:talk',
  ),
  ('answer', 'Ask about the crossing', 'Speak', '@voiceTurn2', 'before:talk'),
  ('draft', 'Type a follow-up', '@voiceDraft', 'Send', 'before:talk'),
  (
    'respond',
    'Compare the map with the river',
    'Send',
    '@voiceTurn4',
    'before:talk',
  ),
  (
    'end',
    'End and return to the same page',
    'End conversation',
    '@page',
    'kit:reader',
  ),
];
