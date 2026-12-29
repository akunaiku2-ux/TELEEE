#![forbid(unsafe_code)]

//! Bounded bot-worker scheduling primitives.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BotHealth {
    New,
    Authorizing,
    Healthy,
    Cooldown,
    Revoked,
    Banned,
    NotAdmin,
    Released,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WorkerBudget {
    capacity: u32,
    available: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BudgetError {
    Exhausted,
}

impl WorkerBudget {
    pub const fn new(capacity: u32) -> Self {
        Self {
            capacity,
            available: capacity,
        }
    }

    pub fn acquire(&mut self, amount: u32) -> Result<(), BudgetError> {
        let Some(next) = self.available.checked_sub(amount) else {
            return Err(BudgetError::Exhausted);
        };
        self.available = next;
        Ok(())
    }

    pub fn refill(&mut self, amount: u32) {
        self.available = self.available.saturating_add(amount).min(self.capacity);
    }

    pub const fn available(self) -> u32 {
        self.available
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_never_goes_negative() -> Result<(), BudgetError> {
        let mut budget = WorkerBudget::new(4);
        budget.acquire(3)?;
        assert_eq!(budget.available(), 1);
        assert_eq!(budget.acquire(2), Err(BudgetError::Exhausted));
        budget.refill(10);
        assert_eq!(budget.available(), 4);
        Ok(())
    }
}
