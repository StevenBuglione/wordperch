final settingsReview = [
  for (final (id, section, mark) in const [
    ('account', 'Reader', 'Reading account'),
    ('activity', 'Your reading', 'Reading goals'),
    ('voice', 'Voice and Ask', 'Voice sample'),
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
      ..._choices('history', 'Keep Ask history for', '90 days'),
    if (id == 'notifications')
      ..._choices('quiet', 'Quiet hours', '10 PM to 7 AM'),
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
    label: id == 'history'
        ? 'Review Ask history duration'
        : 'Review quiet hours',
    target: 'row:$title',
    expected: 'text:$current',
  ),
  (
    id: '${id}Back',
    label: 'Keep $current',
    target: 'Back',
    expected: 'row:$title',
  ),
];
