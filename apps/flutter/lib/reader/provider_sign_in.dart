import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import '../data/api.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'settings/item.dart';
import 'settings/phone_rows.dart';
import 'sign_in_words.dart';

class ProviderSignIn extends StatefulWidget {
  const ProviderSignIn(this.access, {super.key});
  final Access access;
  @override
  State<ProviderSignIn> createState() => _ProviderSignIn();
}

class _ProviderSignIn extends State<ProviderSignIn> {
  String? provider;
  Retold? noticeSaid;
  String? get notice => noticeSaid?.call(shownWords);
  bool linked = false, busy = false;
  @override
  void initState() {
    super.initState();
    unawaited(refresh());
  }

  Future<void> refresh({bool remove = false}) async {
    final access = widget.access;
    if (busy ||
        !access.browser ||
        access.navigate == null ||
        access.api.isDisplay) {
      return;
    }
    setState(() => busy = true);
    try {
      if (remove) {
        await access.api.call(Operation.unlinkOidc);
        if (!mounted) return;
        setState(() {
          linked = false;
          noticeSaid = null;
        });
      }
      final current = await access.api.get(Operation.readerSignInMethods);
      if (!mounted) return;
      final name = (current['oidc'] as Json?)?['name'] as String?;
      setState(() {
        provider = name;
        linked = current['linked'] != null;
        if (name != null) {
          noticeSaid = (w) => signInResult(w, access.takeResult(), name);
        }
      });
    } on Object catch (e) {
      if (mounted && remove) setState(() => noticeSaid = (_) => humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final name = provider;
    if (name == null) return const SizedBox.shrink();
    final action = linked
        ? context.words.settingsUnlink
        : context.words.settingsLink;
    final detail =
        notice ??
        (linked
            ? context.words.settingsOidcLinked
            : context.words.settingsOidcNotLinked(name));
    void change() {
      if (linked) {
        unawaited(refresh(remove: true));
      } else {
        widget.access.navigate!(
          widget.access.api.address(
            Operation.startOidcSignIn,
            query: {'intent': 'link'},
          ),
        );
      }
    }

    if (displayOf(context).mobile) {
      return Semantics(
        liveRegion: true,
        child: PhoneGroup([
          PhoneRow(context.words.settingsSignInWith(name)),
          SettingsItem(
            action,
            action: SettingAction.perform,
            onTap: busy ? null : change,
          ),
        ], footer: detail),
      );
    }
    return ListTile(
      leading: const WpGlyph(Icons.login),
      title: Text(context.words.settingsSignInWith(name)),
      subtitle: Semantics(liveRegion: true, child: Text(detail)),
      trailing: TextButton(
        onPressed: busy ? null : change,
        child: Text(action),
      ),
    );
  }
}
