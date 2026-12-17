import '../../ui/wp_glyph.dart';
import '../../approval/provider_mark.dart';
import '../i18n/language.dart';
import 'package:flutter/material.dart';
import '../../data/personal.dart';
import '../components.dart';
import 'device_controller.dart';
import 'device_controls.dart';
import 'device_capabilities.dart';

/// WordPerch Personal owns only routes absent from the server and vault.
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
    await showPage<void>(
      context,
      Subpage(
        widget.provider.label,
        Align(
          alignment: Alignment.topCenter,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 720),
            child: ListView(
              padding: const EdgeInsets.all(18),
              children: [
                if (!c.chat)
                  ListTile(
                    leading: Icon(Icons.key_outlined),
                    title: Text(context.words.clientPersonalCredits),
                  ),
                DeviceControls(c),
                DeviceCapabilities(
                  widget.provider,
                  passages: widget.accounts.passages,
                ),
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
