import 'package:flutter/material.dart';
import 'common.dart';

class OwnerOverview extends StatelessWidget {
  const OwnerOverview(this.api, this.libraries, {super.key});
  final Api api;
  final VoidCallback libraries;
  @override
  Widget build(
    BuildContext context,
  ) => OwnerSection(api, Operation.adminOverview, (c, value, _) {
    final health = value['health'] as Json? ?? {};
    final urgent = (health['diskPercent'] as int? ?? 0) >= 90;
    final connected = value['kavitaOrigin'] != null;
    final uptime = Duration(seconds: (value['uptimeSeconds'] ?? 0) as int);
    final system = panel([
      Semantics(
        header: true,
        container: true,
        child: text('System health', 20, bold: true),
      ),
      for (final x in const {
        'cpuPercent': 'Processor',
        'memoryPercent': 'Memory',
        'diskPercent': 'Storage',
      }.entries)
        if (health[x.key] case final int percent) ...[
          gap(16),
          between([Text(x.value), Text('$percent%')]),
          gap(10),
          LinearProgressIndicator(value: percent / 100),
        ],
      gap(24),
      Text(
        'Version ${value["version"]} · Up ${uptime.inDays}d ${uptime.inHours % 24}h ${uptime.inMinutes % 60}m',
      ),
    ]);
    final attention = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          container: true,
          child: text('Needs attention', 20, bold: true),
        ),
        gap(14),
        if (!connected)
          ListTile(
            contentPadding: EdgeInsets.zero,
            title: const Text('Connect your first library'),
            trailing: const Icon(Icons.chevron_right),
            onTap: libraries,
          ),
        if (urgent)
          const Text('Storage is nearly full. Check the disk on your server.'),
        if ((value['pluginsWaiting'] as int? ?? 0) > 0)
          Text('${value["pluginsWaiting"]} plugins awaiting review'),
        if (connected && value['readers'] == 0)
          const Text('Invite your first reader.'),
        if (connected &&
            !urgent &&
            value['readers'] != 0 &&
            (value['pluginsWaiting'] as int? ?? 0) == 0)
          const Text('Everything is running normally.'),
        gap(18),
        if (connected)
          ListTile(
            contentPadding: EdgeInsets.zero,
            title: const Text('Kavita'),
            subtitle: Text(value['kavitaOrigin'] as String),
            onTap: libraries,
            trailing: const Icon(Icons.chevron_right),
          ),
      ],
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Wrap(
          spacing: 30,
          runSpacing: 14,
          children: [
            for (final x in const {
              'books': 'Books',
              'readers': 'Readers',
              'devices': 'Devices',
              'plugins': 'Plugins',
            }.entries)
              SizedBox(
                width: 138,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text('${value[x.key] ?? "—"}', 34, bold: true),
                    Text(x.value),
                  ],
                ),
              ),
          ],
        ),
        gap(34),
        LayoutBuilder(
          builder: (_, b) => b.maxWidth >= 740
              ? Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Expanded(child: attention),
                    gap(32),
                    SizedBox(width: 356, child: system),
                  ],
                )
              : Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [attention, gap(20), system],
                ),
        ),
      ],
    );
  });
}
