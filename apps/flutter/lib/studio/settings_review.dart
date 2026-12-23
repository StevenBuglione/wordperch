final settingsReview = [
  for (final (id, section, mark) in const [
    ('account', 'Reader', 'Reading account'),
    ('activity', 'Your reading', 'Reading goals'),
    ('voice', 'Voice and chats', 'Voice sample'),
    ('notes', 'Notes and export', 'Open your Notebook'),
    ('spoilers', 'X-Ray and spoilers', 'Spoilers'),
    ('notifications', 'Notifications', 'New books'),
    ('privacy', 'Privacy', 'Saved on the server'),
    ('library', 'Library and server', 'Server'),
    ('accounts', 'Connected accounts', 'On your server'),
    ('about', 'About', 'Contact administrator'),
  ]) ...[
    (
      id: id,
      label: id == 'account' ? 'Review your account' : 'Open $section',
      target: 'row:$section',
      expected: 'text:$mark',
    ),
    if (id == 'voice')
      ..._choices('history', 'Keep question history for', '90 days'),
    if (id == 'notifications') ...[
      ..._choices('delivery', 'New books', 'Inbox only'),
      ..._choices('quiet', 'Quiet hours', '10 PM to 7 AM'),
      (
        id: 'inbox',
        label: 'Check the spoiler limit in Inbox',
        target: 'row:Inbox',
        expected: 'text:Available after chapter 3',
      ),
      (
        id: 'read',
        label: 'Mark the sample updates as read',
        target: 'Mark all as read',
        expected: 'text:You’re caught up.',
      ),
      (
        id: 'returnAlerts',
        label: 'Return to Notifications',
        target: 'Back',
        expected: 'row:Inbox',
      ),
    ],
    if (id == 'about') ...[
      (
        id: 'feedback',
        label: 'Preview Contact administrator',
        target: 'row:Contact administrator',
        expected: '@input',
      ),
      (
        id: 'problem',
        label: 'Switch from Idea to Problem',
        target: 'Problem',
        expected: 'text:What happened?',
      ),
      (
        id: 'returnAbout',
        label: 'Leave without sending',
        target: 'Back',
        expected: 'row:Contact administrator',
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

List<({String id, String label, String target, String expected})> _choices(
  String id,
  String title,
  String current,
) => [
  (
    id: id,
    label: switch (id) {
      'history' => 'Review question history duration',
      'delivery' => 'See where new book alerts go',
      _ => 'Review quiet hours',
    },
    target: 'row:$title',
    expected: switch (id) {
      'history' => 'text:Forever',
      'delivery' => 'text:Phones only',
      _ => 'text:9 PM to 7 AM',
    },
  ),
  (
    id: '${id}Back',
    label: 'Keep $current',
    target: '@back',
    expected: 'row:$title',
  ),
];

final formReview = [
  for (final (id, label, action, marker) in const [
    (
      'stats',
      'Check today’s progress',
      'row:Your reading',
      'text:Reading goals',
    ),
    (
      'goals',
      'Inspect daily and yearly goals',
      'text:Reading goals',
      'Save goals',
    ),
    ('keepGoals', 'Keep both goals', 'Cancel', 'text:Reading goals'),
    ('statsDone', 'Return to Settings', 'Back', 'row:Your reading'),
    (
      'notebook',
      'Review notes and highlights',
      'row:Notes and export',
      'text:Export your data',
    ),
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
      'text:Open your Notebook',
    ),
    ('notebookDone', 'Return to Settings', 'Back', 'row:Notes and export'),
    ('data', 'Inspect saved data', 'row:Privacy', 'text:Forget a book'),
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
    ('forgetDone', 'Return to privacy', 'Back', 'text:Forget a book'),
    ('dataDone', 'Return to Settings', 'Back', 'row:Privacy'),
    (
      'linked',
      'Inspect connected accounts',
      'row:Connected accounts',
      'text:Kavita account',
    ),
    ('key', 'Inspect the empty sample form', 'text:Kavita account', '@input'),
    ('keepKey', 'Cancel without linking', 'Cancel', 'text:Kavita account'),
    ('linkedDone', 'Return to Settings', 'Back', 'row:Connected accounts'),
  ])
    (id: id, label: label, target: action, expected: marker),
];
