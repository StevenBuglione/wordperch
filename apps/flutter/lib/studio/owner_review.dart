typedef OwnerStep = ({
  String id,
  String label,
  String scene,
  String target,
  String expected,
});

final serverReview = <OwnerStep>[
  for (final (id, title, scene, mark) in const [
    ('people', 'People', 'adminReaders', 'row:Messages from readers'),
    ('libraries', 'Libraries', 'adminLibraries', 'text:Replace Kavita'),
    ('plugins', 'Plugins', 'adminPlugins', 'text:Open Library'),
    ('address', 'Secure address', 'adminAddress', 'text:Just my devices'),
    ('updates', 'Updates', 'adminUpdates', 'text:Update now'),
    ('backups', 'Backups', 'adminBackups', 'text:Back up now'),
    ('advanced', 'Advanced', 'adminAdvanced', 'row:Company sign-in and groups'),
  ]) ...[
    (
      id: id,
      label: 'Review $title',
      scene: scene,
      target: 'row:$title',
      expected: mark,
    ),
    if (id == 'advanced')
      for (final (inner, name, place, found) in const [
        (
          'identity',
          'Company sign-in and groups',
          'adminIdentity',
          'Identity provider',
        ),
        ('keys', 'API keys', 'adminKeys', 'New administrator key'),
        (
          'ai',
          'AI programs and services',
          'adminAi',
          'Allow readers to connect their own Claude plan',
        ),
        ('jobs', 'Activity', 'adminJobs', 'Refresh sample library'),
        ('details', 'Server details', 'adminSettings', 'System health'),
      ]) ...[
        (
          id: inner,
          label: 'Review $name',
          scene: place,
          target: 'row:$name',
          expected: 'text:$found',
        ),
        (
          id: '${inner}Back',
          label: 'Return to Advanced',
          scene: 'adminAdvanced',
          target: 'Back',
          expected: 'row:$name',
        ),
      ],
    (
      id: '${id}Back',
      label: 'Return to Your server',
      scene: 'admin',
      target: id == 'updates' ? '@back' : 'Back',
      expected: 'row:$title',
    ),
  ],
];

const accessReview = [
  (
    'reject',
    'Check the sample error',
    'Sign in',
    'text:Check your username and password, then try again.',
  ),
  (
    'invitation',
    'Open the invitation page',
    'text:I have an invitation',
    'text:Accept your invitation',
  ),
  ('invited', 'Return to sign-in', 'Back', 'text:Sign in to WordPerch'),
  (
    'help',
    'Show other ways back in',
    'text:Can’t sign in?',
    'text:Use a code from the admin',
  ),
  (
    'code',
    'Use a code from the admin',
    'text:Use a code from the admin',
    'text:Use your code',
  ),
  ('reader', 'Return to sign-in', 'Back', 'text:Sign in to WordPerch'),
];
