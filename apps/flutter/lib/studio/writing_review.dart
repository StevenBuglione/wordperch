const revisionText =
    'Mara checks the tide lines against the map. The river has changed.';
const revisedNote = 'The missing bridge\n\n$revisionText\n\n#memory #maps';
const writingReview = [
  (
    'revise',
    'Revise the thought below the passage',
    '@revise',
    'Undo',
    'before:editor',
  ),
  ('undo', 'Recover the original wording', 'Undo', 'Redo', 'before:editor'),
  ('redo', 'Keep the revision', 'Redo', 'Undo', 'before:editor'),
  (
    'save',
    'Save and read it in context',
    'text:Save',
    'Read passage',
    'before:note',
  ),
  (
    'history',
    'Compare with the original',
    'Note history',
    'Restore version 2',
    'before:versions',
  ),
  (
    'inspect',
    'Check what restoring would do',
    'Restore version 2',
    'text:Cancel',
    'before:versions',
  ),
  (
    'keep',
    'Keep the current wording',
    'text:Cancel',
    'Restore version 2',
    'before:versions',
  ),
  ('back', 'Return to the saved note', 'Back', 'Read passage', 'before:note'),
  (
    'passage',
    'Check the highlighted words',
    'Read passage',
    '@citation',
    'kit:reader',
  ),
  (
    'return',
    'Resume the same note',
    'Close book',
    'Read passage',
    'before:note',
  ),
];
