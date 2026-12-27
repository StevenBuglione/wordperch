import '../../domain/ai_account.dart';
import '../i18n/language.dart';

extension AccountWords on AiAccount {
  String status(ReaderStrings w) => switch (state) {
    'connected' => w.aiAccountConnected,
    'other_account' => w.aiAccountOther,
    'needs_sign_in' => key ? w.aiAccountKeyAgain : w.aiAccountAgain,
    'signed_out' => w.aiAccountOut,
    'not_for_you' => reason ?? w.aiAccountNotYours,
    _ => w.aiAccountUnavailable,
  };

  String action(ReaderStrings w) => switch ((key, state == 'needs_sign_in')) {
    (true, true) => w.aiAccountReplaceKey,
    (true, false) => w.aiAccountAddKey,
    (false, true) => w.aiAccountAgain,
    (false, false) => w.aiAccountSignIn,
  };

  String removal(ReaderStrings w) => key
      ? w.aiAccountRemoveKey
      : method == 'paste_code'
      ? w.aiAccountSignOut
      : w.aiAccountDisconnect;
}
