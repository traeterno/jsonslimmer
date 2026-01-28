use std::collections::HashMap;

type Bindings = HashMap<Vec<String>, (u16, Value)>;

#[repr(u8)]
#[derive(Debug, Clone)]
pub enum Value
{
	Boolean(bool),
	Number(f64),
	String(String)
}

#[derive(Debug)]
pub struct Dictonary
{
	id_size: u8,
	values: Bindings
}

impl Dictonary
{
	// Create new Dictionary from JSON scheme.
	pub fn init(base: &json::JsonValue) -> Self
	{
		let values = parse_recursive(
			base, vec![], 0
		);
		
		let id_size =
			if values.len() <= u8::MAX as usize { 1 }
			else if values.len() <= u16::MAX as usize { 2 }
			else { 3 };
		Self { id_size, values }
	}

	pub fn from_raw(data: Vec<u8>) -> Self
	{
		let id_size = data[0];
		let mut values = Bindings::new();
		let mut offset = 1;
		while offset < data.len()
		{
			let id = match id_size
			{
				1 => data[offset] as u16,
				2 => u16::from_be_bytes([data[offset], data[offset + 1]]),
				_ => unreachable!()
			};
			offset += id_size as usize;
			let value = match data[offset]
			{
				0 => Value::Number(0.0),
				1 => Value::Boolean(false),
				2 => Value::String(String::new()),
				_ => unreachable!()
			};
			offset += 1;
			let path = {
				let mut buf = vec![];
				while data[offset] != 0
				{
					buf.push(data[offset]);
					offset += 1;
				}
				offset += 1;
				String::from_utf8_lossy(&buf).to_string()
			};
			values.insert(
				path.split("/").map(|x| x.to_string())
				.collect::<Vec<String>>(),
				(id, value)
			);
		}
		Self { id_size, values }
	}

	// Pack the JSON dictionary into ID-value pairs.
	pub fn pack(&self, obj: json::JsonValue) -> Vec<(u16, Value)>
	{
		pack_recursive(&obj, &self.values, vec![])
	}

	// Unpack the ID-value pairs into JSON dictionary.
	pub fn unpack(&self, data: Vec<(u16, Value)>) -> json::JsonValue
	{
		let mut ir = vec![];
		for (id, value) in data
		{
			for (path, (index, var)) in &self.values
			{
				if *index == id
				{
					ir.push((path.clone(), value));
					break;
				}
			}
		}
		let mut out = json::object!{};
		for (path, value) in ir
		{
			unpack_recursive(
				&mut out,
				path, value
			);
		}
		out
	}

	// Get sorted Path-Value pairs.
	pub fn sorted(&self) -> Vec<(Vec<String>, Value)>
	{
		let mut out = vec![];
		out.resize(
			self.values.len(),
			(vec![], Value::Boolean(false))
		);
		for x in &self.values
		{
			out[x.1.0 as usize] = (x.0.clone(), x.1.1.clone());
		}
		out
	}

	// Get Value from ID.
	pub fn get_type(&self, var: u16) -> Option<Value>
	{
		for (_, (id, value)) in &self.values
		{
			if *id == var { return Some(value.clone()); }
		}
		None
	}

	pub fn to_raw(&self) -> Vec<u8>
	{
		let mut out = vec![ self.id_size ];
		for (path, (id, value)) in &self.values
		{
			out.append(&mut match self.id_size
			{
				1 => vec![*id as u8],
				2 => id.to_be_bytes().to_vec(),
				x => panic!("Unavailable ID size: {x}")
			});
			out.append(&mut match value.clone()
			{
				Value::Number(_) => vec![0],
				Value::Boolean(_) => vec![1],
				Value::String(_) => vec![2]
			});
			let p = path.join("/");
			out.append(&mut [p.as_bytes().to_vec(), vec![0u8]].concat());
		}
		out
	}

	pub fn ir2bin(&self, ir: Vec<(u16, Value)>) -> Vec<u8>
	{
		let mut out = vec![];
		for (id, value) in ir
		{
			out.append(&mut match self.id_size
			{
				1 => vec![id as u8],
				2 => id.to_be_bytes().to_vec(),
				x => panic!("Unavailable ID size: {x}")
			});
			out.append(&mut match value
			{
				Value::Boolean(x) => vec![if x { 1 } else { 0 }],
				Value::Number(x) => x.to_be_bytes().to_vec(),
				Value::String(x) => [x.as_bytes().to_vec(), vec![0u8]].concat()
			});
		}
		out
	}

	pub fn bin2ir(&self, data: Vec<u8>) -> Vec<(u16, Value)>
	{
		let mut out = vec![];
		let mut offset = 0;
		while offset < data.len()
		{
			let id = match self.id_size
			{
				1 => data[offset] as u16,
				2 => u16::from_be_bytes([data[offset], data[offset + 2]]),
				_ => unreachable!()
			};
			offset += self.id_size as usize;
			if let Some(v) = self.get_type(id)
			{
				let value = match v
				{
					Value::Boolean(_) =>
					{
						offset += 1;
						Value::Boolean(data[offset - 1] == 1)
					}
					Value::Number(_) =>
					{
						offset += 8;
						Value::Number(f64::from_be_bytes([
							data[offset - 8], data[offset - 7],
							data[offset - 6], data[offset - 5],
							data[offset - 4], data[offset - 3],
							data[offset - 2], data[offset - 1]
						]))
					}
					Value::String(_) =>
					{
						Value::String({
							let mut v = vec![];
							while data[offset] != 0
							{
								v.push(data[offset]);
								offset += 1;
							}
							offset += 1;
							String::from_utf8_lossy(&v).to_string()
						})
					}
				};
				out.push((id, value));
			}
			else
			{
				println!("Unknown ID: {id}");
				offset = data.len();
			}
		}
		out
	}

	pub fn quick_send(&self, obj: json::JsonValue) -> Vec<u8>
	{
		self.ir2bin(self.pack(obj))
	}

	pub fn quick_recv(&self, data: Vec<u8>) -> json::JsonValue
	{
		self.unpack(self.bin2ir(data))
	}
}

fn parse_recursive(
	obj: &json::JsonValue,
	prefix: Vec<String>,
	mut count: u16
) -> Bindings
{
	let mut out = Bindings::new();

	if obj.is_array()
	{
		for i in 0..obj.len()
		{
			let x = &obj[i];
			let name = [prefix.clone(), vec![i.to_string()]].concat();
			let new = parse_recursive(
				x, name, count
			);
			new.iter().for_each(|x|
			{
				out.insert(x.0.clone(), x.1.clone());
			});
			count += new.len() as u16;
		}
	}
	if obj.is_object()
	{
		for (name, value) in obj.entries()
		{
			let name = [prefix.clone(), vec![name.to_string()]].concat();
			let new = parse_recursive(
				value, name, count
			);
			new.iter().for_each(|x|
			{
				out.insert(x.0.clone(), x.1.clone());
			});
			count += new.len() as u16;
		}
	}
	if obj.is_boolean()
	{
		out.insert(prefix.to_owned(), (count, Value::Boolean(false)));
	}
	if obj.is_number()
	{
		out.insert(prefix.to_owned(), (count, Value::Number(0.0)));
	}
	if obj.is_string()
	{
		out.insert(prefix.to_owned(), (count, Value::String(String::new())));
	}

	out
}

fn pack_recursive(
	obj: &json::JsonValue,
	bind: &Bindings,
	prefix: Vec<String>
) -> Vec<(u16, Value)>
{
	let mut out = vec![];
	if obj.is_array()
	{
		for i in 0..obj.len()
		{
			out.append(&mut pack_recursive(
				&obj[i], bind,
				[prefix.clone(), vec![i.to_string()]].concat()
			));
		}
	}
	else if obj.is_object()
	{
		for (var, value) in obj.entries()
		{
			out.append(&mut pack_recursive(
				value, bind,
				[prefix.clone(), vec![var.to_string()]].concat()
			));
		}
	}
	else if let Some(entry) = bind.get(&prefix)
	{
		match &entry.1
		{
			Value::Boolean(_) if obj.is_boolean() =>
			{
				out.push((entry.0,
					Value::Boolean(obj.as_bool().unwrap())
				));
			}
			Value::Number(_) if obj.is_number() =>
			{
				out.push((entry.0,
					Value::Number(obj.as_f64().unwrap())
				));
			}
			Value::String(_) if obj.is_string() =>
			{
				out.push((entry.0,
					Value::String(obj.as_str().unwrap().to_string())
				));
			}
			x =>
			{
				println!("Failed to pass type check");
				println!("Path: {prefix:?}");
				println!("Expected: {x:?}, got: {obj}");
			}
		}
	}
	out
}

fn unpack_recursive(
	obj: &mut json::JsonValue,
	mut path: Vec<String>,
	value: Value
)
{
	if path.len() == 1
	{
		if path[0].parse::<usize>().is_ok()
		{
			match value
			{
				Value::Boolean(x) => { obj.push(x); }
				Value::Number(x) => { obj.push(x); }
				Value::String(x) => { obj.push(x); }
			}
		}
		else
		{
			match value
			{
				Value::Boolean(x) => { obj.insert(&path[0], x); }
				Value::Number(x) => { obj.insert(&path[0], x); }
				Value::String(x) => { obj.insert(&path[0], x); }
			}
		}
	}
	else
	{
		let name = path.remove(0);
		let mut entry;
		if let Ok(id) = name.parse::<usize>()
		{
			if obj[id].is_null() { entry = json::object!{}; }
			else { entry = obj[id].clone(); }
		}
		else
		{
			if obj[&name].is_null() { entry = json::object!{}; }
			else { entry = obj[&name].clone(); }
		}
		unpack_recursive(&mut entry, path, value);
		if let Ok(id) = name.parse::<usize>()
		{
			obj[id] = entry;
		}
		else
		{
			obj.insert(&name, entry);
		}
	}
}