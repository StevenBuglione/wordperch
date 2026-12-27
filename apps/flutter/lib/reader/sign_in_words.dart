import 'i18n/language.dart';

String? signInResult(ReaderStrings w, String? code, String provider) {
  if (code == null || !RegExp(r'^[a-z_]{1,40}$').hasMatch(code)) return null;
  return switch (code) {
    'signed_in' || 'owner_signed_in' => null,
    'oidc_linked' => w.connectResultLinked(provider),
    'oidc_not_linked' => w.connectResultNotLinked(provider),
    'oidc_account_needed' => w.connectResultAccountNeeded,
    'oidc_identity_in_use' => w.connectResultInUse(provider),
    'oidc_role_denied' => w.connectResultDenied(provider),
    'oidc_cancelled' => w.connectResultCancelled(provider),
    'oidc_state_invalid' => w.connectResultElsewhere,
    'oidc_reader_inactive' => w.connectResultPaused,
    'oidc_unavailable' ||
    'oidc_issuer_mismatch' ||
    'oidc_pkce_unsupported' ||
    'oidc_misconfigured' => w.connectResultNoAnswer(provider),
    'sign_in_required' => w.connectResultSignInFirst(provider),
    _ => w.connectResultUnfinished(provider),
  };
}
