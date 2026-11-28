use super::super::{Line, Outcome, Session};

/// Forward a chain block to zapgui. Parse first so invalid chains are
/// rejected before the chain request is sent. Parse errors are separately
/// forwarded for clipboard copying. `input` is what the user typed,
/// verbatim, including any newlines from a paste.
pub fn run(input: &str, session: &mut Session) -> Outcome {
    if let Err(e) = zap_wire::chain::parse(input) {
        let mut message = format!("zap: nothing was sent. {e}.");
        if let Some(rep) = zap_wire::repair::repair(input, &e) {
            message.push_str(&format!(
                " Proposed fix: {}. Type y to send the corrected chain.",
                rep.changes.join("; ")
            ));
            session.pending_chain_repair = Some(rep.corrected);
        }
        let copy_request = format!("copy-error\n{message}");
        match crate::general_util::socket::send(&copy_request) {
            Ok(reply) if reply.body.starts_with("zap error:") => {
                return Outcome::Print(vec![
                    Line::error(message),
                    Line::error(reply.body),
                ]);
            }
            Ok(_) => {}
            Err(copy_error) => {
                return Outcome::Print(vec![
                    Line::error(message),
                    Line::error(format!(
                        "zap: could not send the error to zapgui for clipboard copying: {copy_error}"
                    )),
                ]);
            }
        }
        return Outcome::Print(vec![Line::error(message)]);
    }
    let cwd = session.cwd.display().to_string();
    let payload = format!("{}\n{}", cwd, input);
    session.pending_chain_input = Some(input.to_string());
    match crate::general_util::socket::open_chain_run(&payload) {
        Ok(sess) => Outcome::Streaming(sess),
        Err(e) => Outcome::Print(vec![Line::error(e)]),
    }
}