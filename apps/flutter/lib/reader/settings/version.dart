import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../data/api.dart';
import '../../data/release.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'phone_rows.dart';

enum UpdateDevice { web, phone, tablet, tv }

({String value, String detail}) versionLine(
  ReaderStrings words,
  int build,
  String label,
  int? server,
  UpdateDevice device,
) {
  if (build <= 0) {
    return (value: label, detail: words.optionsVersionDevelopment);
  }
  if (server == null || server <= 0) return (value: '$build', detail: label);
  if (server <= build) {
    return (value: words.optionsVersionUpToDate(build), detail: label);
  }
  final action = switch (device) {
    UpdateDevice.web => words.optionsUpdateWeb,
    UpdateDevice.phone => words.optionsUpdatePhone,
    UpdateDevice.tablet => words.optionsUpdateTablet,
    UpdateDevice.tv => words.optionsUpdateTv,
  };
  return (value: '$build', detail: words.optionsVersionNewer(server, action));
}

class VersionDetails extends StatefulWidget {
  const VersionDetails(this.api, {super.key});
  final Api api;

  @override
  State<VersionDetails> createState() => _VersionDetailsState();
}

class _VersionDetailsState extends State<VersionDetails> {
  late Future<int?> _server = ReaderRelease(widget.api).serverBuild();

  @override
  void didUpdateWidget(VersionDetails oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.api != oldWidget.api) {
      _server = ReaderRelease(widget.api).serverBuild();
    }
  }

  Future<void> _notes() async {
    try {
      if (await launchUrl(
        ReaderRelease(widget.api).notes,
        mode: LaunchMode.externalApplication,
      )) {
        return;
      }
    } on Object catch (_) {}
    if (mounted) toast(context, context.words.clientCouldnTOpenTheLink);
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final d = displayOf(context);
    final device = d.couch
        ? UpdateDevice.tv
        : kIsWeb
        ? UpdateDevice.web
        : d.mobile
        ? UpdateDevice.phone
        : UpdateDevice.tablet;
    if (d.mobile) {
      return FutureBuilder<int?>(
        future: _server,
        builder: (context, state) {
          final line = versionLine(w, appBuild, appLabel, state.data, device);
          return Column(
            children: [
              PhoneGroup([
                PhoneRow(w.settingsVersion, value: line.value),
                if (!widget.api.isDisplay)
                  PhoneRow(
                    w.settingsReleaseNotes,
                    subtitle: w.settingsReleaseNotesNote,
                    disclosure: false,
                    tint: Tones.of(context).accent,
                    trailing: WpGlyph(
                      Icons.open_in_new,
                      size: 21,
                      color: Tones.of(context).accent,
                    ),
                    onTap: _notes,
                  ),
              ], footer: line.detail),
              PhoneGroup([
                PhoneRow(
                  w.settingsConnectedTo,
                  value: widget.api.server.authority,
                ),
              ]),
            ],
          );
        },
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        FutureBuilder<int?>(
          future: _server,
          builder: (context, state) {
            final line = versionLine(
              w,
              appBuild,
              appLabel,
              state.connectionState == ConnectionState.done ? state.data : null,
              device,
            );
            return ListTile(
              title: Wrap(
                alignment: WrapAlignment.spaceBetween,
                spacing: 12,
                children: [Text(w.settingsVersion), Text(line.value)],
              ),
              subtitle: Text(line.detail),
            );
          },
        ),
        if (!d.couch && !widget.api.isDisplay)
          ListTile(
            title: Text(w.settingsReleaseNotes),
            subtitle: Text(w.settingsReleaseNotesNote),
            trailing: const WpGlyph(Icons.open_in_new),
            onTap: _notes,
          ),
        ListTile(
          title: Text(w.settingsConnectedTo),
          subtitle: Text(widget.api.server.authority),
        ),
      ],
    );
  }
}

class SignInServer extends StatelessWidget {
  const SignInServer(
    this.host, {
    required this.compact,
    this.change,
    this.inline = false,
    this.busy = false,
    super.key,
  });
  final String host;
  final bool compact, inline, busy;
  final VoidCallback? change;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    if (inline) {
      final name = Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 2,
        children: [
          text(host, 17, color: muted, tracking: -.22),
          text('WordPerch $appLabel', 13, color: muted),
        ],
      );
      if (change == null) return name;
      final button = TextButton(
        onPressed: busy ? null : change,
        child: Text(context.words.setupSigninChange),
      );
      if (MediaQuery.textScalerOf(context).scale(17) > 23) {
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [name, button],
        );
      }
      return Row(
        children: [
          Expanded(child: name),
          button,
        ],
      );
    }
    return Container(
      decoration: pane(radius: 14, fill: tones.ink.withValues(alpha: .05)),
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
      child: Row(
        spacing: 12,
        children: [
          if (!compact)
            Container(
              width: 36,
              height: 36,
              decoration: pane(
                radius: 10,
                fill: tones.ink.withValues(alpha: .06),
              ),
              child: WpGlyph(
                Icons.dns_outlined,
                size: 18,
                color: tones.secondary,
              ),
            ),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 2,
              children: [
                text(host, compact ? 15 : 16, bold: true, height: 1.25),
                text('WordPerch $appLabel', 12, color: muted),
              ],
            ),
          ),
          if (change != null)
            TextButton(
              onPressed: busy ? null : change,
              child: Text(context.words.setupSigninChange),
            ),
        ],
      ),
    );
  }
}
