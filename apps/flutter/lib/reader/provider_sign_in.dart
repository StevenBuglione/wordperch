import 'dart:async';

import 'package:flutter/material.dart';

import '../data/access.dart';
import '../data/api.dart';
import 'components.dart';
import 'i18n/language.dart';

class ProviderSignIn extends StatefulWidget {
  const ProviderSignIn(this.access, {super.key});
  final Access access;
  @override
  State<ProviderSignIn> createState() => _ProviderSignIn();
}

class _ProviderSignIn extends State<ProviderSignIn> {
  String? provider, notice;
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
          notice = null;
        });
      }
      final current = await access.api.get(Operation.readerSignInMethods);
      if (!mounted) return;
      final name = (current['oidc'] as Json?)?['name'] as String?;
      setState(() {
        provider = name;
        linked = current['linked'] != null;
        if (name != null) notice = access.takeResult(name);
      });
    } on Object catch (e) {
      if (mounted && remove) setState(() => notice = humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final name = provider;
    if (name == null) return const SizedBox.shrink();
    return ListTile(
      leading: const Icon(Icons.login),
      title: Text('Sign in with $name'),
      subtitle: Semantics(
        liveRegion: true,
        child: Text(
          notice ??
              (linked
                  ? 'Linked. Unlinking keeps you signed in here.'
                  : 'Not linked yet. You’ll confirm it on $name’s own page.'),
        ),
      ),
      trailing: TextButton(
        onPressed: busy
            ? null
            : () {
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
              },
        child: Text(
          linked ? context.words.settingsUnlink : context.words.settingsLink,
        ),
      ),
    );
  }
}
