import '../../data/api/models.g.dart';
import '../i18n/language.dart';
import 'common.dart';

String? addressFault(ReaderStrings w, String code) => switch (code) {
  'address_maker_stopped' => w.addressFaultStopped,
  'tailscale_unreachable' => w.addressFaultUnreachable,
  'tailscale_sign_in_ended' => w.addressFaultEnded,
  'tailscale_removed' => w.addressFaultRemoved,
  'certificate_limited' => w.addressFaultLimited,
  'certificate_not_made' => w.addressFaultCertificate,
  'address_not_found' => w.addressFaultNotFound,
  'address_not_kept' => w.addressFaultNotKept,
  'address_not_offered' => w.addressFaultNotOffered,
  'address_exists' => w.addressFaultExists,
  _ => null,
};

String addressRefusal(ReaderStrings w, Object failure) =>
    (failure is ApiFailure ? addressFault(w, failure.code) : null) ??
    humanError(failure);

bool asksForSignIn(ServerFault problem) =>
    {'tailscale_sign_in_ended', 'tailscale_removed'}.contains(problem.code);

({String title, String note}) addressStep(
  ReaderStrings w,
  ServerAddressPhase phase,
) => switch (phase) {
  ServerAddressPhase.signIn => (
    title: w.addressSignIn,
    note: w.addressSignInNote,
  ),
  ServerAddressPhase.approve => (
    title: w.addressApprove,
    note: w.addressApproveNote,
  ),
  ServerAddressPhase.approvePublic => (
    title: w.addressApprovePublic,
    note: w.addressApprovePublicNote,
  ),
  ServerAddressPhase.certificate => (
    title: w.addressCertificate,
    note: w.addressCertificateNote,
  ),
  ServerAddressPhase.checking => (
    title: w.addressChecking,
    note: w.addressCheckingNote,
  ),
  ServerAddressPhase.off ||
  ServerAddressPhase.starting ||
  ServerAddressPhase.ready ||
  ServerAddressPhase.trouble => (
    title: w.addressStarting,
    note: w.addressStartingNote,
  ),
};

bool staysListed(ServerAddress found) =>
    found.problem?.code != 'tailscale_removed' &&
    (found.signedInUntil != null || found.origin != null);
