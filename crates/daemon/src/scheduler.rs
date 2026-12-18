//! Multi-lane (`P0` / `P1` / `P2`) bounded outbound scheduler for MFP v2 WebSocket connections.
//!
//! Priority order (strict):
//! - `P0`: RPC responses, `mcsl.file.upload.ack`, ping/control frames
//! - `P1`: Typed event notifications and interactive PTY console output
//! - `P2`: Bulk binary payloads such as file download chunks

use tokio::sync::mpsc;

/// Logical priority lane for outbound WebSocket frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lane {
    P0,
    P1,
    P2,
}

/// An outbound frame payload queued for delivery over a WebSocket connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutboundFrame {
    Text(String),
    Binary(Vec<u8>),
}

/// Per-lane bounded queue capacities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaneCapacities {
    pub p0: usize,
    pub p1: usize,
    pub p2: usize,
}

impl Default for LaneCapacities {
    fn default() -> Self {
        Self {
            p0: 256,
            p1: 512,
            p2: 32,
        }
    }
}

/// Error returned when enqueueing an outbound frame fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnqueueError {
    /// The target lane reached its bounded capacity (slow consumer backpressure).
    Full,
    /// The receiver end of the scheduler has been dropped.
    Closed,
}

/// Cloneable producer handle for enqueueing frames onto `P0`, `P1`, or `P2`.
#[derive(Clone)]
pub struct OutboundSender {
    p0: mpsc::Sender<OutboundFrame>,
    p1: mpsc::Sender<OutboundFrame>,
    p2: mpsc::Sender<OutboundFrame>,
}

impl OutboundSender {
    /// Attempt to enqueue a frame without blocking, returning [`EnqueueError::Full`] on backpressure.
    pub fn try_send(&self, lane: Lane, frame: OutboundFrame) -> Result<(), EnqueueError> {
        let tx = match lane {
            Lane::P0 => &self.p0,
            Lane::P1 => &self.p1,
            Lane::P2 => &self.p2,
        };
        tx.try_send(frame).map_err(|err| match err {
            mpsc::error::TrySendError::Full(_) => EnqueueError::Full,
            mpsc::error::TrySendError::Closed(_) => EnqueueError::Closed,
        })
    }
}

/// Consumer handle that always drains `P0`, then `P1`, then `P2`.
pub struct OutboundReceiver {
    p0: mpsc::Receiver<OutboundFrame>,
    p1: mpsc::Receiver<OutboundFrame>,
    p2: mpsc::Receiver<OutboundFrame>,
}

impl OutboundReceiver {
    /// Wait for the next outbound frame in strict `P0 > P1 > P2` priority order.
    ///
    /// Returns `None` once all senders have been dropped and all lanes are empty.
    pub async fn recv(&mut self) -> Option<OutboundFrame> {
        // Fast path: drain strictly by priority before parking.
        if let Ok(frame) = self.p0.try_recv() {
            return Some(frame);
        }
        if let Ok(frame) = self.p1.try_recv() {
            return Some(frame);
        }
        if let Ok(frame) = self.p2.try_recv() {
            return Some(frame);
        }

        tokio::select! {
            biased;
            msg = self.p0.recv() => msg,
            msg = self.p1.recv() => msg,
            msg = self.p2.recv() => msg,
        }
    }
}

/// Create a paired [`OutboundSender`] and [`OutboundReceiver`] with the given lane capacities.
pub fn channel(capacities: LaneCapacities) -> (OutboundSender, OutboundReceiver) {
    let (p0_tx, p0_rx) = mpsc::channel(capacities.p0.max(1));
    let (p1_tx, p1_rx) = mpsc::channel(capacities.p1.max(1));
    let (p2_tx, p2_rx) = mpsc::channel(capacities.p2.max(1));
    (
        OutboundSender {
            p0: p0_tx,
            p1: p1_tx,
            p2: p2_tx,
        },
        OutboundReceiver {
            p0: p0_rx,
            p1: p1_rx,
            p2: p2_rx,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn drains_strictly_p0_then_p1_then_p2() {
        let (tx, mut rx) = channel(LaneCapacities::default());
        tx.try_send(Lane::P2, OutboundFrame::Text("p2".into()))
            .unwrap();
        tx.try_send(Lane::P1, OutboundFrame::Text("p1".into()))
            .unwrap();
        tx.try_send(Lane::P0, OutboundFrame::Text("p0".into()))
            .unwrap();

        assert_eq!(rx.recv().await, Some(OutboundFrame::Text("p0".into())));
        assert_eq!(rx.recv().await, Some(OutboundFrame::Text("p1".into())));
        assert_eq!(rx.recv().await, Some(OutboundFrame::Text("p2".into())));
    }

    #[test]
    fn reports_full_on_bounded_backpressure() {
        let (tx, _rx) = channel(LaneCapacities {
            p0: 1,
            p1: 1,
            p2: 1,
        });
        tx.try_send(Lane::P2, OutboundFrame::Binary(vec![1]))
            .unwrap();
        assert_eq!(
            tx.try_send(Lane::P2, OutboundFrame::Binary(vec![2])),
            Err(EnqueueError::Full)
        );
    }
}
