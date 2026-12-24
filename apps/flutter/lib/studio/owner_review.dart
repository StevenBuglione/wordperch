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
    ('backups', 'Backups', 'adminBackups', 'text:Back up now'),
    ('updates', 'Updates', 'admin', 'text:Back up before you update.'),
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

final ownerReview = <OwnerStep>[
  for (final (id, title, scene, mark) in const [
    ('libraries', 'Libraries', 'adminLibraries', 'Replace Kavita'),
    (
      'readers',
      'Readers and devices',
      'adminReaders',
      'Invite a WordPerch reader',
    ),
    ('identity', 'Sign-in', 'adminIdentity', 'Identity provider'),
    ('home', 'Home', 'adminHome', 'Preview'),
    (
      'ai',
      'AI and X-Ray',
      'adminAi',
      'Allow readers to connect their own Claude plan',
    ),
    ('plugins', 'Plugins', 'adminPlugins', 'Open Library'),
    ('jobs', 'Jobs', 'adminJobs', 'Refresh sample library'),
    ('keys', 'API keys', 'adminKeys', 'New administrator key'),
    ('feedback', 'Feedback', 'adminFeedback', 'Reply'),
    ('settings', 'Server settings', 'adminSettings', 'Offline copies'),
  ]) ...[
    (
      id: id,
      label: 'Review $title',
      scene: scene,
      target: 'row:$title',
      expected: 'text:$mark',
    ),
    if (id == 'readers') ...[
      (
        id: 'invite',
        label: 'Inspect the invitation form',
        scene: scene,
        target: 'row:Invite a WordPerch reader',
        expected: 'Cancel',
      ),
      (
        id: 'cancelInvite',
        label: 'Cancel without inviting anyone',
        scene: scene,
        target: 'Cancel',
        expected: 'row:Invite a WordPerch reader',
      ),
    ],
    if (id == 'keys') ...[
      (
        id: 'expiry',
        label: 'Check expiration choices',
        scene: scene,
        target: 'row:Expires',
        expected: 'text:No expiry',
      ),
      (
        id: 'expiryBack',
        label: 'Keep the current expiration',
        scene: scene,
        target: '@back',
        expected: 'text:$mark',
      ),
    ],
    if (id == 'settings') ...[
      (
        id: 'space',
        label: 'Check offline storage choices',
        scene: scene,
        target: 'row:Offline copies',
        expected: 'text:10 GB',
      ),
      (
        id: 'spaceBack',
        label: 'Leave the storage limit unchanged',
        scene: scene,
        target: '@back',
        expected: 'text:$mark',
      ),
    ],
    (
      id: '${id}Back',
      label: 'Return to Administration',
      scene: 'admin',
      target: 'Back',
      expected: 'text:System health',
    ),
  ],
];

const accessReview = [
  (
    'reject',
    'Check the sample error',
    'Sign in',
    'text:Check your details and try again.',
  ),
  (
    'options',
    'Show other ways to sign in',
    'text:More sign-in options',
    'text:Use a Kavita API key',
  ),
  (
    'key',
    'Switch to an API key',
    'text:Use a Kavita API key',
    'text:Use a password',
  ),
  (
    'add',
    'Include an invitation',
    'text:I have an invitation',
    'text:Remove invitation',
  ),
  (
    'remove',
    'Remove the invitation',
    'text:Remove invitation',
    'text:I have an invitation',
  ),
  (
    'password',
    'Return to username and password',
    'text:Use a password',
    'text:Use a Kavita API key',
  ),
  (
    'owner',
    'Inspect owner sign-in',
    'text:Owner sign-in',
    'text:Set up your server',
  ),
  ('reader', 'Return to reader sign-in', 'Back', 'text:Use a Kavita API key'),
];
