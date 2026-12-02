import {
  Body,
  Button,
  Container,
  Head,
  Heading,
  Html,
  Preview,
  Text,
} from "@react-email/components";

interface WelcomeEmailProps {
  name?: string;
  dashboardUrl?: string;
}

export function WelcomeEmail({
  name = "Ada",
  dashboardUrl = "https://example.com/dashboard",
}: WelcomeEmailProps) {
  return (
    <Html>
      <Head />
      <Preview>Welcome to Acme, {name}</Preview>
      <Body style={body}>
        <Container style={container}>
          <Heading style={heading}>Welcome to Acme, {name}</Heading>
          <Text style={text}>
            Your account is ready. Open your dashboard to finish setting it up.
          </Text>
          <Button href={dashboardUrl} style={button}>
            Open the dashboard
          </Button>
        </Container>
      </Body>
    </Html>
  );
}

WelcomeEmail.PreviewProps = { name: "Ada" } satisfies WelcomeEmailProps;

export default WelcomeEmail;

const body = { backgroundColor: "#f4f4f5", fontFamily: "system-ui, sans-serif" };
const container = {
  backgroundColor: "#ffffff",
  margin: "40px auto",
  padding: "32px",
  maxWidth: "480px",
};
const heading = { fontSize: "22px", color: "#18181b" };
const text = { fontSize: "15px", lineHeight: "24px", color: "#3f3f46" };
const button = {
  backgroundColor: "#18181b",
  color: "#ffffff",
  padding: "12px 20px",
  borderRadius: "6px",
};
