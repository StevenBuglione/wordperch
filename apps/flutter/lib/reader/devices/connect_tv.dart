import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/pairing.dart';
import '../../domain/tv_code.dart';
import '../../kit.dart';
import '../../native/code_scanner.dart';
import '../../ui/haptics.dart';
import '../../ui/hint_ink.dart';
import '../../ui/leave_page.dart';
import '../../ui/whole_label.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../perch/scan_page.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import 'tv_question.dart';

Future<bool> approveTv(
  BuildContext context,
  Pairing service,
  String code, {
  bool scanned = false,
}) async {
  try {
    final target = await service.review(code);
    if (!context.mounted) return false;
    final wishes = await askToConnect(
      context,
      target['name'] as String,
      ai: target['ai'] as bool?,
      byUse: target['aiByUse'] as bool?,
    );
    if (wishes == null) return false;
    await service.approve(
      target['id'] as String,
      code,
      askFirst: wishes.asks,
      ai: wishes.ai,
      aiByUse: wishes.byUse,
    );
    return true;
  } on Object catch (e) {
    if (context.mounted) {
      toast(
        context,
        e is ApiFailure && e.status == 404
            ? scanned
                  ? context.words.remoteCodeEnded
                  : context.words.clientNoTVIsWaitingWithThatCode
            : humanError(e),
      );
    }
    return false;
  }
}

class ConnectTvPage extends StatefulWidget {
  const ConnectTvPage(
    this.api, {
    this.code,
    this.scanner = const PhoneCodeScanner(),
    super.key,
  });
  final Api api;
  final String? code;
  final CodeScanner scanner;
  @override
  State<ConnectTvPage> createState() => _ConnectTvPage();
}

class _ConnectTvPage extends State<ConnectTvPage> {
  late final field = TextEditingController(text: widget.code);
  final typing = FocusNode();
  bool busy = false, scans = false, scanned = false;

  @override
  void initState() {
    super.initState();
    if (widget.code == null) {
      unawaited(_offerScan());
      return;
    }
    scanned = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) unawaited(review());
    });
  }

  @override
  void dispose() {
    field.dispose();
    typing.dispose();
    super.dispose();
  }

  Future<void> _offerScan() async {
    final able = await widget.scanner.available();
    if (!mounted) return;
    if (!able) return typing.requestFocus();
    setState(() => scans = true);
  }

  Future<void> scan() async {
    if (busy) return;
    FocusManager.instance.primaryFocus?.unfocus();
    String? found;
    final end = await showPerchScan(
      context,
      scanner: widget.scanner,
      read: (text) {
        final code = tvCodeIn(text);
        if (code == null) return ScanReading.refused((w) => w.remoteScanWrong);
        return ScanReading.known(() async {
          found = code;
          return (ReaderStrings w) => w.remoteTvFound;
        });
      },
    );
    if (!mounted) return;
    if (end == ScanEnd.typing) return typing.requestFocus();
    if (found case final code? when end == ScanEnd.found) {
      field.text = code;
      scanned = true;
      await review();
    }
  }

  Future<void> review() async {
    if (busy || field.text.trim().length < 4) return;
    setState(() => busy = true);
    final connected = await approveTv(
      context,
      Pairing(widget.api),
      field.text,
      scanned: scanned,
    );
    if (!mounted) return;
    if (connected) {
      Haptics.success();
      toast(context, context.words.remoteConnected);
      leavePage(context, true);
    } else {
      setState(() => busy = scanned = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = Tones.of(context);
    final (plain, whole) = WholeLabel.of(
      context,
      w.clientCodeOnYourTV,
      type(17, color: hintInk(context)),
    );
    return PhoneSettingsPage(w.clientConnectTV, [
      if (scans)
        PhoneGroup([
          PhoneRow(
            w.remoteScan,
            leading: WpGlyph(Icons.center_focus_strong, color: tones.accent),
            disclosure: false,
            tint: tones.accent,
            onTap: busy ? null : scan,
          ),
        ]),
      PhoneGroup([
        TextField(
          controller: field,
          enabled: !busy,
          focusNode: typing,
          autocorrect: false,
          enableSuggestions: false,
          textCapitalization: TextCapitalization.characters,
          textInputAction: TextInputAction.go,
          style: type(17, color: tones.ink),
          decoration: InputDecoration(
            hintText: plain,
            hint: whole,
            filled: false,
            border: InputBorder.none,
            contentPadding: const EdgeInsets.symmetric(
              horizontal: 20,
              vertical: 15,
            ),
          ),
          onSubmitted: (_) => review(),
        ),
        ValueListenableBuilder(
          valueListenable: field,
          builder: (context, value, _) {
            final ready = value.text.trim().length >= 4 && !busy;
            return PhoneRow(
              w.clientReviewDevice,
              leading: WpGlyph(
                Icons.tv,
                color: ready ? tones.accent : tones.secondary,
              ),
              disclosure: false,
              tint: ready ? tones.accent : tones.secondary,
              onTap: ready ? review : null,
            );
          },
        ),
      ], footer: w.devicesConnectTvNote),
    ]);
  }
}
