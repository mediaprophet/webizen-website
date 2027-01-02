// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Platform-free `.vibe` / `"VBC1"` controller compilation, caching, and metered execution.

use crate::actuation_caps::ActuationLocalHost;
use crate::error::CoreError;
use std::collections::BTreeMap;
use std::sync::Arc;
use vibe::bytecode::{compile, decode_chunk, encode_chunk, Chunk, Vm, MAX_CODE};
use vibe::{Budget, Value as VibeValue};

/// Compiled `"VBC1"` program cached once per controller key.
#[derive(Clone, Debug)]
pub struct CompiledVibeController {
    pub cache_key: String,
    pub chunk: Arc<Chunk>,
}

/// Cache of verified `.vibe` / `"VBC1"` controllers with deterministic step metering.
#[derive(Default)]
pub struct VibeControllerBank {
    entries: BTreeMap<String, Arc<CompiledVibeController>>,
    host: ActuationLocalHost,
}

impl VibeControllerBank {
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse, type-check, and compile VibeScript source into a cached `"VBC1"` chunk.
    pub fn mount_source(
        &mut self,
        cache_key: impl Into<String>,
        source: &str,
    ) -> Result<Arc<CompiledVibeController>, CoreError> {
        let key = cache_key.into();
        if let Some(existing) = self.entries.get(&key) {
            return Ok(existing.clone());
        }
        let program = vibe::load_program(source)
            .map_err(|d| CoreError::VibeCompile(d.message))?;
        let chunk = compile(&program)
            .map_err(|e| CoreError::VibeCompile(format!("{e:?}")))?;
        if chunk.code.len() > MAX_CODE {
            return Err(CoreError::VibeCompile(format!(
                "VBC1 code {} bytes exceeds MAX_CODE ({MAX_CODE})",
                chunk.code.len()
            )));
        }
        let ctrl = Arc::new(CompiledVibeController {
            cache_key: key.clone(),
            chunk: Arc::new(chunk),
        });
        self.entries.insert(key, ctrl.clone());
        Ok(ctrl)
    }

    /// Decode and cache a pre-compiled `"VBC1"` binary chunk.
    pub fn mount_vbc1(
        &mut self,
        cache_key: impl Into<String>,
        vbc1_bytes: &[u8],
    ) -> Result<Arc<CompiledVibeController>, CoreError> {
        let key = cache_key.into();
        if let Some(existing) = self.entries.get(&key) {
            return Ok(existing.clone());
        }
        let chunk = decode_chunk(vbc1_bytes)
            .map_err(|e| CoreError::Vbc1Decode(format!("{e:?}")))?;
        let ctrl = Arc::new(CompiledVibeController {
            cache_key: key.clone(),
            chunk: Arc::new(chunk),
        });
        self.entries.insert(key, ctrl.clone());
        Ok(ctrl)
    }

    /// Encode a mounted controller back into portable `"VBC1"` bytes.
    pub fn encode_vbc1(&self, cache_key: &str) -> Result<Vec<u8>, CoreError> {
        let ctrl = self
            .entries
            .get(cache_key)
            .ok_or_else(|| CoreError::VibeNotFound(cache_key.to_string()))?;
        Ok(encode_chunk(&ctrl.chunk))
    }

    /// Call a named function inside a mounted `"VBC1"` controller under a strict step budget.
    pub fn call(
        &mut self,
        cache_key: &str,
        fn_name: &str,
        args: &[VibeValue],
        max_steps: u64,
    ) -> Result<VibeValue, CoreError> {
        let ctrl = self
            .entries
            .get(cache_key)
            .cloned()
            .ok_or_else(|| CoreError::VibeNotFound(cache_key.to_string()))?;
        let fn_idx = ctrl
            .chunk
            .find_function(fn_name)
            .ok_or_else(|| CoreError::VibeExec(format!("function '{fn_name}' not found in '{cache_key}'")))?;
        let mut vm = Vm::new(&ctrl.chunk, &mut self.host, Budget::from_steps(max_steps));
        vm.call_function(fn_idx, args)
            .map_err(|e| CoreError::VibeExec(format!("{cache_key}::{fn_name}: {e:?}")))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn contains(&self, cache_key: &str) -> bool {
        self.entries.contains_key(cache_key)
    }
}
