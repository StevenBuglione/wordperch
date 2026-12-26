import 'package:material_ui/material_ui.dart';

import '../../approval/provider_mark.dart';
import '../../data/personal.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/pane.dart';
import 'device_capabilities.dart';
import 'device_controller.dart';
import 'device_controls.dart';

class DeviceAccountRow extends StatefulWidget {
  const DeviceAccountRow(
    this.accounts,
    this.reader,
    this.provider, {
    super.key,
  });
  final PersonalAccounts accounts;
  final String reader;
  final PersonalProvider provider;
  @override
  State<DeviceAccountRow> createState() => _DeviceAccountRowState();
}

class _DeviceAccountRowState extends State<DeviceAccountRow> {
  late final overview = DeviceController(
    widget.accounts,
    widget.reader,
    widget.provider,
    0,
  );
  late Future<Summary> info = overview.slots().then(summarize);
  @override
  void dispose() {
    overview.dispose();
    super.dispose();
  }

  Future<void> open(int slot) async {
    final c = DeviceController(
      widget.accounts,
      widget.reader,
      widget.provider,
      slot,
    );
    await openPreference<void>(
      context,
      Subpage.flowing(
        widget.provider.label,
        (context) => Align(
          alignment: Alignment.topCenter,
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: settingsColumn(context, 720)),
            child: ListView(
              padding: flowInsets(context, const EdgeInsets.all(18)),
              children: [
                if (!c.chat)
                  ListTile(
                    leading: const WpGlyph(Icons.key_outlined),
                    title: Text(context.words.clientPersonalCredits),
                  ),
                DeviceControls(c),
                DeviceCapabilities(widget.provider),
              ],
            ),
          ),
        ),
      ),
    );
    if (mounted) setState(() => info = overview.slots().then(summarize));
  }

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: info,
    builder: (c, snapshot) {
      final summary = snapshot.data;
      return Semantics(
        container: true,
        child: ListTile(
          leading: switch (widget.provider) {
            PersonalProvider.chatgpt => ProviderMark.openai.badge,
            PersonalProvider.openrouter => ProviderMark.openrouter.badge,
          },
          title: Text(widget.provider.label),
          subtitle: Text('On this device · ${summary?.label ?? "Checking…"}'),
          trailing: const WpGlyph(Icons.chevron_right),
          onTap: () => open(summary?.slot ?? 0),
        ),
      );
    },
  );
}
