import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:material_ui/material_ui.dart';

import '../../data/access.dart';
import '../../data/ai_accounts.dart';
import '../../data/api.dart';
import '../intelligence/account_detail.dart';
import '../intelligence/sign_in.dart';
import '../settings/heading.dart';

class AiSignIn {
  const AiSignIn(this.accounts, this.list, this.account, this.reader);
  final AiAccounts accounts;
  final AccountList list;
  final AiAccount account;
  final String reader;

  static Future<AiSignIn?> find(Api api, String provider) async {
    if (api.isDisplay) return null;
    final me = await Access(api, browser: kIsWeb).restore();
    if (me == null) return null;
    final accounts = AiAccounts(api, me.id);
    final list = await accounts.list();
    final account = list.find(provider);
    if (account == null || !account.available) return null;
    return AiSignIn(accounts, list, account, me.name);
  }

  Future<bool> start(BuildContext context) async {
    if (account.canStart) {
      return connectAccount(context, accounts, account, reader);
    }
    await openPreference<void>(
      context,
      AccountDetail(accounts, account.id, reader, list),
    );
    return true;
  }
}
