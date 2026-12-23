typedef SettingsStep = ({
  String id,
  String label,
  String target,
  String expected,
});

final settingsReview = <SettingsStep>[
  for (final (id, section, mark) in const [
    ('account', 'Account', 'row:Your data'),
    ('theme', 'Theme & text', 'row:App theme'),
    ('ai', 'AI & voice', 'row:AI accounts'),
    ('notifications', 'Notifications', 'text:Daily reading reminder'),
    ('library', 'Library & downloads', 'row:Your libraries'),
    ('help', 'Help', 'row:Contact your server’s admin'),
  ]) ...[
    (id: id, label: 'Open $section', target: 'row:$section', expected: mark),
    if (id == 'theme') ...const [
      (
        id: 'size',
        label: 'See the text sizes',
        target: 'row:Text size',
        expected: 'text:Larger',
      ),
      (
        id: 'sizeKept',
        label: 'Keep the current size',
        target: '@back',
        expected: 'row:Text size',
      ),
    ],
    if (id == 'help') ...const [
      (
        id: 'feedback',
        label: 'Preview a message to the admin',
        target: 'row:Contact your server’s admin',
        expected: '@input',
      ),
      (
        id: 'problem',
        label: 'Switch from Idea to Problem',
        target: 'Problem',
        expected: 'text:What happened?',
      ),
      (
        id: 'feedbackKept',
        label: 'Leave without sending',
        target: 'Back',
        expected: 'row:Contact your server’s admin',
      ),
    ],
    (
      id: '${id}Back',
      label: 'Return to Settings',
      target: 'Back',
      expected: 'row:$section',
    ),
  ],
];

final formReview = <SettingsStep>[
  for (final (id, label, action, marker) in const [
    ('profile', 'Open your account', 'row:Account', 'row:Your data'),
    ('data', 'Inspect saved data', 'row:Your data', 'text:Export your data'),
    (
      'export',
      'Preview the ZIP contents',
      'text:Export your data',
      'text:Markdown files',
    ),
    ('markdown', 'See the Markdown folder', 'text:Markdown files', '@input'),
    (
      'archive',
      'Preview the restore file',
      'text:WordPerch archive',
      'text:Download',
    ),
    (
      'zip',
      'Return to ZIP',
      'text:Everything, in one ZIP',
      'text:What goes in',
    ),
    (
      'exportDone',
      'Leave without downloading',
      'Back',
      'text:Export your data',
    ),
    (
      'forget',
      'Find a book in progress',
      'text:Forget a book',
      'text:The River Gate',
    ),
    (
      'warning',
      'Check what would be removed',
      'text:The River Gate',
      'text:Cancel',
    ),
    (
      'keepBook',
      'Keep this book’s history',
      'text:Cancel',
      'text:The River Gate',
    ),
    ('forgetDone', 'Return to your data', 'Back', 'text:Forget a book'),
    ('dataDone', 'Return to Account', 'Back', 'row:Your data'),
    ('profileDone', 'Return to Settings', 'Back', 'row:Account'),
    (
      'linked',
      'Inspect connected libraries',
      'row:Library & downloads',
      'row:Your libraries',
    ),
    (
      'sources',
      'See where your books come from',
      'row:Your libraries',
      'text:Link Kavita',
    ),
    ('key', 'Inspect the empty sample form', 'text:Link Kavita', '@input'),
    ('keepKey', 'Cancel without linking', 'Cancel', 'text:Link Kavita'),
    ('sourcesDone', 'Return to your library', 'Back', 'row:Your libraries'),
    ('linkedDone', 'Return to Settings', 'Back', 'row:Library & downloads'),
  ])
    (id: id, label: label, target: action, expected: marker),
];
