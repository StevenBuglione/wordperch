import 'package:flutter/material.dart';
import '../domain/home_rows.dart';
import 'components.dart';
import 'device_style.dart';

class HomeSettings extends StatelessWidget {
  const HomeSettings({super.key});
  @override
  Widget build(BuildContext context) {
    final style = StyleScope.of(context)!;
    final rows = style.settings.homeRows;
    void save(HomeRows next) => style.change((s) => s.setHomeRows(next));
    final tv = displayOf(context).couch;
    return Subpage(
      'Home',
      Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: tv ? 990 : 720),
          child: ListView(
            padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 8),
            children: [
              ListTile(
                subtitle: Text(
                  'Only on this ${tv ? 'TV' : 'device'}. A row with nothing in it stays out of the way on its own.',
                ),
              ),
              for (final row in rows.visible.entries)
                SwitchListTile(
                  key: ValueKey(row.key),
                  title: Text(HomeRows.labels[row.key]!),
                  value: row.value,
                  onChanged: (v) => save(rows.show(row.key, v)),
                ),
              ListTile(
                title: const Text('Order of rows'),
                subtitle: Text(
                  rows.shown.isEmpty
                      ? 'No rows'
                      : rows.shown.map((k) => HomeRows.labels[k]).join(', '),
                ),
                trailing: const Icon(Icons.chevron_right),
                onTap: () async {
                  final selected = await showPanel<String>(
                    context,
                    Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        ListTile(
                          title: const Text('Put first'),
                          subtitle: const Text(
                            'Choose a row to put it first. Do it again to build the order you want.',
                          ),
                        ),
                        for (final id in rows.visible.keys)
                          ListTile(
                            title: Text(HomeRows.labels[id]!),
                            trailing: id == rows.visible.keys.first
                                ? const Icon(Icons.check)
                                : null,
                            onTap: () => Navigator.pop(context, id),
                          ),
                      ],
                    ),
                  );
                  if (selected != null && context.mounted) {
                    save(rows.first(selected));
                  }
                },
              ),
              ListTile(
                title: const Text('Back to the usual order'),
                trailing: const Text('Reset'),
                onTap: () => save(HomeRows.read(null)),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
