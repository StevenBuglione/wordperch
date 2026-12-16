import 'package:flutter/material.dart';
import '../data/access.dart';
import '../kit.dart';
import 'components.dart';

class OwnerPage extends StatefulWidget {
  const OwnerPage(this.access, {super.key});
  final Access access;
  @override
  State<OwnerPage> createState() => _OwnerPage();
}

class _OwnerPage extends State<OwnerPage> {
  late var data = widget.access.owner();
  @override
  Widget build(BuildContext context) => Subpage(
    'Administration',
    Pending(
      data,
      (overview) {
        if (overview == null) {
          return const Notice('Sign in as the owner to manage this server.');
        }
        return Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 720),
            child: ListView(
              padding: const EdgeInsets.all(24),
              children: [
                text('Server overview', 34, book: true),
                gap(8),
                text('Version ${overview["version"]}', 17, color: muted),
                gap(26),
                for (final item in {
                  'books': 'Books',
                  'readers': 'Readers',
                  'devices': 'Devices',
                  'plugins': 'Plugins',
                  'pluginsWaiting': 'Awaiting review',
                }.entries)
                  if (overview[item.key] != null)
                    ListTile(
                      contentPadding: EdgeInsets.zero,
                      title: Text(item.value),
                      trailing: text('${overview[item.key]}', 20),
                    ),
                gap(28),
                text('System health', 24, bold: true),
                gap(16),
                for (final item in {
                  'cpuPercent': 'Processor',
                  'memoryPercent': 'Memory',
                  'diskPercent': 'Storage',
                }.entries)
                  if (overview['health']?[item.key] case final int percent) ...[
                    between([Text(item.value), Text('$percent%')]),
                    gap(10),
                    LinearProgressIndicator(value: percent / 100),
                    gap(22),
                  ],
                action(
                  'Refresh',
                  Icons.refresh,
                  () => setState(() {
                    data = widget.access.owner();
                  }),
                ),
              ],
            ),
          ),
        );
      },
      retry: () => setState(() {
        data = widget.access.owner();
      }),
    ),
  );
}
