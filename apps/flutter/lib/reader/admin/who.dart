import 'package:material_ui/material_ui.dart';

import '../settings/phone_rows.dart';
import 'common.dart';

typedef People = ({String? me, Map<String, String> names});

Future<People> findPeople(Api api) async {
  final readers = await api.get(Operation.adminReaders);
  String? me;
  try {
    me = (await api.get(Operation.currentOwner))['id'] as String?;
  } on ApiFailure catch (_) {}
  return (
    me: me,
    names: {
      for (final reader in items(readers, 'readers'))
        if (reader['active'] != false)
          reader['id'] as String: reader['name'] as String,
    },
  );
}

class WhoGroup extends StatelessWidget {
  const WhoGroup(
    this.title,
    this.people,
    this.readers,
    this.allow, {
    this.always,
    super.key,
  });
  final String title;
  final People people;
  final Set<String> readers;
  final ValueChanged<Set<String>> allow;
  final String? always;

  @override
  Widget build(BuildContext context) {
    final rows = [
      for (final MapEntry(key: id, value: name) in people.names.entries)
        if (always == null || id != people.me)
          PhoneToggle(
            name,
            readers.contains(id),
            (on) => allow(on ? {...readers, id} : readers.difference({id})),
          ),
    ];
    if (rows.isNotEmpty) return PhoneGroup(rows, title: title, footer: always);
    return switch (always) {
      null => const SizedBox.shrink(),
      final only => PhoneGroup([
        Padding(
          padding: const EdgeInsets.fromLTRB(20, 16, 18, 16),
          child: text(only, PhoneType.row, tracking: -.12),
        ),
      ], title: title),
    };
  }
}
