import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/pairing.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../admin/decision.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';

Future<bool> approveTv(
  BuildContext context,
  Pairing service,
  String code,
) async {
  try {
    final target = await service.review(code);
    if (!context.mounted) return false;
    final accepted = await ownerDecision(
      context,
      context.words.devicesConnectNamed(target['name'] as String),
      context.words.clientThisTVWillBeAbleToShow,
      context.words.devicesConnect,
      destructive: false,
    );
    if (accepted != true) return false;
    await service.approve(target['id'] as String, code);
    return true;
  } on Object catch (e) {
    if (context.mounted) {
      toast(
        context,
        e is ApiFailure && e.status == 404
            ? context.words.clientNoTVIsWaitingWithThatCode
            : humanError(e),
      );
    }
    return false;
  }
}

class ConnectTvPage extends StatefulWidget {
  const ConnectTvPage(this.api, {this.code, super.key});
  final Api api;
  final String? code;
  @override
  State<ConnectTvPage> createState() => _ConnectTvPage();
}

class _ConnectTvPage extends State<ConnectTvPage> {
  late final field = TextEditingController(text: widget.code);
  bool busy = false;

  @override
  void initState() {
    super.initState();
    if (widget.code == null) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) unawaited(review());
    });
  }

  @override
  void dispose() {
    field.dispose();
    super.dispose();
  }

  Future<void> review() async {
    if (busy || field.text.trim().length < 4) return;
    setState(() => busy = true);
    final connected = await approveTv(context, Pairing(widget.api), field.text);
    if (!mounted) return;
    if (connected) {
      Navigator.pop(context, true);
    } else {
      setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = Tones.of(context);
    return PhoneSettingsPage(w.clientConnectTV, [
      PhoneGroup([
        TextField(
          controller: field,
          enabled: !busy,
          autofocus: widget.code == null,
          autocorrect: false,
          enableSuggestions: false,
          textCapitalization: TextCapitalization.characters,
          textInputAction: TextInputAction.go,
          style: type(17, color: tones.ink),
          decoration: InputDecoration(
            hintText: w.clientCodeOnYourTV,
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
