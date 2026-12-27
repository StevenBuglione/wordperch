enum Destined { readwise, folder, address, plugin }

enum Sent {
  highlight('highlight.created'),
  note('note.created'),
  finished('book.finished'),
  chapter('chapter.completed'),
  quiz('quiz.completed'),
  added('book.added');

  const Sent(this.event);
  final String event;
}

enum Standing { fine, paused, lost }

typedef Sending = ({
  String id,
  Destined to,
  String name,
  List<Sent> kinds,
  Standing standing,
});

const _arriving = {'delivered', 'skipped', 'retrying'};

List<Sending> sendings(
  List<Map<String, Object?>> automations,
  List<Map<String, Object?>> targets,
) => [
  for (final one in automations)
    (
      id: one['id']! as String,
      to: switch (one['target']) {
        'readwise' => Destined.readwise,
        'markdown' => Destined.folder,
        'webhook' => Destined.address,
        _ => Destined.plugin,
      },
      name: _pluginName(one, targets) ?? one['label']! as String,
      kinds: [
        for (final kind in Sent.values)
          if ((one['events'] as List? ?? const []).contains(kind.event)) kind,
      ],
      standing: one['paused'] == true
          ? Standing.paused
          : switch ((one['last'] as Map?)?['state']) {
              null => Standing.fine,
              final state when _arriving.contains(state) => Standing.fine,
              _ => Standing.lost,
            },
    ),
];

String? _pluginName(
  Map<String, Object?> one,
  List<Map<String, Object?>> targets,
) => one['plugin'] == null
    ? null
    : targets
              .where(
                (target) =>
                    target['plugin'] == one['plugin'] &&
                    target['hook'] == one['hook'],
              )
              .firstOrNull?['label']
          as String?;
